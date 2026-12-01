//! Voix de batterie analogique type Simmons SDS-V : modèle par blocs, version 0.2.
//!
//! Un VCO triangle à commande linéaire, un générateur de bruit, un filtre
//! passe-bas 4 pôles qui ne traite que le bruit, des enveloppes RC et trois
//! VCA, puis un écrêtage doux. Le calcul se fait à deux fois la fréquence
//! d'échantillonnage, puis il est décimé par un filtre demi-bande.
//!
//! Les constantes de temps du decay viennent du schéma annoté du module tom
//! (manuel de service SDS-V). Voir `SCHEMA.md` pour le relevé et ses limites.
//!
//! Garanties pour le thread audio : aucune allocation après [`Voice::new`],
//! aucun verrou, aucune dépendance, pas de `unsafe`.
//!
//! [356] Intégré dans Flash Drum par `super::sdsv::SdsvVoice` (qui apporte le
//! contrat de retrigger [179], la vélocité et le volume). Le modèle autonome
//! reste bit-compatible avec sa référence ; dans Flash Drum, sa VCA finale de
//! vélocité est neutralisée (le mixeur applique déjà la force) et les réglages
//! continus se recalculent en cours de frappe ([`Voice::update_params`]).

#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::f64::consts::PI;

/// Plus petite constante de temps du decay : 10 kΩ × 0,47 µF (relevé du schéma).
pub const TAU_MIN: f32 = 0.0047;
/// Plus grande constante de temps du decay : 1,01 MΩ × 0,94 µF (relevé du schéma).
pub const TAU_MAX: f32 = 0.95;

// Hypothèses : valeurs absentes des annotations du schéma.
/// Seuil des VCA : le son s'arrête en temps fini.
const K_ENV: f64 = 0.12;
/// Course du balayage du filtre à 100 %, en octaves.
const SWEEP_OCT: f64 = 4.0;
/// Passe-bas RC en sortie du triangle, en Hz.
const RC_HZ: f64 = 700.0;
/// Temps de charge des condensateurs d'enveloppe, en secondes.
const ATTACK_S: f64 = 0.0003;

/// Constante de temps de l'impulsion de hauteur « rimshot », en secondes.
const RIM_TAU: f64 = 0.012;
/// Constante de temps du fondu de coupure ([`Voice::choke`]), en secondes.
const CHOKE_TAU: f64 = 0.003;
/// Passe-haut de sortie qui retire le continu, en Hz.
const DC_HZ: f64 = 15.0;

const HB_TAPS: usize = 63;
const HB_MID: usize = (HB_TAPS - 1) / 2;
const HB_BETA: f64 = 8.0;
const FIR_LEN: usize = 64;

/// Facteur de suréchantillonnage interne.
pub const OVERSAMPLING: usize = 2;

/// Retard de la voix, en échantillons de sortie (filtre de décimation).
/// À déclarer à l'hôte si le plugin compense sa latence ; 0,31 ms à 48 kHz.
pub const LATENCY_SAMPLES: usize = 15;

/// Réglages d'une voix. Ils sont lus au moment de la frappe : une
/// modification prend effet à la frappe suivante.
///
/// Les valeurs hors plage sont ramenées dans la plage par [`Params::sanitized`],
/// appelé par [`Voice::trigger`].
/// Caractère de la voix : quelles lois relient les enveloppes à la hauteur et
/// au filtre (sdsv-voice 0.3). Les corrections techniques sont communes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    /// Lois relues sur le schéma : bend linéaire en Hz, de même durée que le
    /// decay ; filtre balayé par l'enveloppe qui suit la frappe.
    #[default]
    Schematic,
    /// Lois du premier modèle : bend en octaves sur une enveloppe à seuil,
    /// filtre balayé par cette enveloppe, plus une ouverture fixe selon la frappe.
    Classic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Caractère de la voix. Voir [`Model`].
    pub model: Model,
    /// « Tone » : hauteur visée par le VCO, en Hz. Plage 10 à 5000.
    /// Le son glisse vers cette hauteur sans forcément l'atteindre avant de s'éteindre.
    pub tone: f32,
    /// « Bend » : écart de hauteur au départ, en octaves. Positif = le son
    /// part au-dessus du ton et descend. Plage -4 à 4. Le glissement est
    /// linéaire en Hz.
    pub bend: f32,
    /// Durée du bend, en multiple de la constante de temps du decay.
    /// 1 = comportement du circuit. Plage 0,02 à 4.
    pub bend_time: f32,
    /// Si vrai, la profondeur du bend suit la force de frappe (toms, hi-hat).
    /// Faux sur la grosse caisse et la caisse claire.
    pub bend_vel: bool,
    /// « Decay » : constante de temps du réseau RC, en secondes.
    /// Plage [`TAU_MIN`] à [`TAU_MAX`]. Une frappe forte s'éteint en 2,2 fois
    /// cette valeur environ.
    pub decay: f32,
    /// « Noise » : coupure du filtre au repos, en Hz. Plage 20 à 20000.
    pub cutoff: f32,
    /// Balayage du filtre par l'enveloppe qui suit la frappe, 0 à 1
    /// (1 = 4 octaves à pleine force).
    pub sweep: f32,
    /// Résonance, 0 à 1. À 1 le filtre sonne fort mais n'auto-oscille pas
    /// (contre-réaction de 3,8, seuil à 4).
    pub reso: f32,
    /// « Noise / Tone » : 0 = ton seul, 1 = bruit seul.
    pub bal: f32,
    /// « Click / Drum » : 0 à 1. Baisse le corps, pas le click.
    pub click: f32,
    /// Durée du click jusqu'au silence, en millisecondes. Plage 1 à 1000.
    /// La valeur relevée sur le schéma correspondrait à 740 ms environ.
    pub click_ms: f32,
    /// Niveau du click, 0 à 2. 1 = circuit d'origine, 0 = « click defeat ».
    pub click_level: f32,
    /// Modulation « rimshot » de la hauteur, en octaves, active seulement
    /// au-dessus de 60 % de force de frappe. Plage 0 à 3.
    pub rim: f32,
    /// Si vrai, le triangle passe par le filtre RC (tout sauf la caisse claire).
    pub rc: bool,
    /// Modèle `Classic` seulement : ouverture fixe du filtre selon la frappe,
    /// en octaves à pleine force. Plage 0 à 4. Ignoré en modèle `Schematic`.
    pub vel_bright: f32,
}

impl Params {
    /// Grosse caisse.
    pub const BASS: Params = Params {
        model: Model::Schematic,
        tone: 52.0,
        bend: 1.2,
        bend_time: 1.0,
        bend_vel: false,
        decay: 0.150,
        cutoff: 500.0,
        sweep: 0.75,
        reso: 0.0,
        bal: 0.40,
        click: 0.35,
        click_ms: 78.0,
        click_level: 1.0,
        rim: 0.0,
        rc: true,
        vel_bright: 0.0,
    };
    /// Caisse claire : triangle brut, filtre résonant non balayé, rimshot.
    pub const SNARE: Params = Params {
        model: Model::Schematic,
        tone: 185.0,
        bend: 0.5,
        bend_time: 1.0,
        bend_vel: false,
        decay: 0.125,
        cutoff: 7000.0,
        sweep: 0.0,
        reso: 0.67,
        bal: 0.62,
        click: 0.30,
        click_ms: 120.0,
        click_level: 1.0,
        rim: 0.5,
        rc: false,
        vel_bright: 0.0,
    };
    /// Tom aigu.
    pub const TOM1: Params = Params {
        model: Model::Schematic,
        tone: 230.0,
        bend: 1.0,
        bend_time: 1.0,
        bend_vel: true,
        decay: 0.190,
        cutoff: 1500.0,
        sweep: 0.75,
        reso: 0.0,
        bal: 0.38,
        click: 0.30,
        click_ms: 100.0,
        click_level: 1.0,
        rim: 0.0,
        rc: true,
        vel_bright: 0.0,
    };
    /// Tom médium.
    pub const TOM2: Params = Params {
        tone: 160.0,
        decay: 0.230,
        cutoff: 1250.0,
        ..Params::TOM1
    };
    /// Tom grave.
    pub const TOM3: Params = Params {
        tone: 105.0,
        decay: 0.290,
        cutoff: 1000.0,
        ..Params::TOM1
    };
    /// Basse tenue : pas de bend, decay long, presque pas de bruit.
    pub const SUB: Params = Params {
        model: Model::Schematic,
        tone: 41.0,
        bend: 0.0,
        bend_time: 1.0,
        bend_vel: false,
        decay: 0.900,
        cutoff: 300.0,
        sweep: 0.5,
        reso: 0.0,
        bal: 0.05,
        click: 0.10,
        click_ms: 40.0,
        click_level: 0.4,
        rim: 0.0,
        rc: true,
        vel_bright: 0.0,
    };

    /// Grosse caisse, modèle classique.
    pub const CLASSIC_BASS: Params = Params {
        model: Model::Classic,
        tone: 52.0,
        bend: 1.6,
        bend_time: 0.30,
        bend_vel: false,
        decay: 0.152,
        cutoff: 350.0,
        sweep: 0.75,
        reso: 0.0,
        bal: 0.40,
        click: 0.35,
        click_ms: 78.0,
        click_level: 1.0,
        rim: 0.0,
        rc: true,
        vel_bright: 1.5,
    };
    /// Caisse claire, modèle classique.
    pub const CLASSIC_SNARE: Params = Params {
        model: Model::Classic,
        tone: 185.0,
        bend: 0.5,
        bend_time: 0.35,
        bend_vel: false,
        decay: 0.125,
        cutoff: 4200.0,
        sweep: 0.0,
        reso: 0.6,
        bal: 0.62,
        click: 0.30,
        click_ms: 120.0,
        click_level: 1.0,
        rim: 0.5,
        rc: false,
        vel_bright: 1.0,
    };
    /// Tom aigu, modèle classique.
    pub const CLASSIC_TOM1: Params = Params {
        model: Model::Classic,
        tone: 230.0,
        bend: 1.0,
        bend_time: 0.60,
        bend_vel: true,
        decay: 0.188,
        cutoff: 900.0,
        sweep: 0.75,
        reso: 0.0,
        bal: 0.38,
        click: 0.30,
        click_ms: 100.0,
        click_level: 1.0,
        rim: 0.0,
        rc: true,
        vel_bright: 1.5,
    };
    /// Tom médium, modèle classique.
    pub const CLASSIC_TOM2: Params = Params {
        tone: 160.0,
        decay: 0.233,
        cutoff: 750.0,
        ..Params::CLASSIC_TOM1
    };
    /// Tom grave, modèle classique.
    pub const CLASSIC_TOM3: Params = Params {
        tone: 105.0,
        decay: 0.287,
        cutoff: 600.0,
        ..Params::CLASSIC_TOM1
    };
    /// Basse tenue, modèle classique.
    pub const CLASSIC_SUB: Params = Params {
        model: Model::Classic,
        tone: 41.0,
        bend: 0.0,
        bend_time: 0.30,
        bend_vel: false,
        decay: 0.895,
        cutoff: 200.0,
        sweep: 0.5,
        reso: 0.0,
        bal: 0.05,
        click: 0.10,
        click_ms: 40.0,
        click_level: 0.4,
        rim: 0.0,
        rc: true,
        vel_bright: 1.0,
    };

    /// Les six préréglages de la page de démonstration, avec leur nom.
    pub const PRESETS: [(&'static str, Params); 6] = [
        ("Bass", Params::BASS),
        ("Snare", Params::SNARE),
        ("Tom 1", Params::TOM1),
        ("Tom 2", Params::TOM2),
        ("Tom 3", Params::TOM3),
        ("Sub", Params::SUB),
    ];

    /// Les six préréglages du modèle `Classic`, dans le même ordre.
    pub const PRESETS_CLASSIC: [(&'static str, Params); 6] = [
        ("Bass", Params::CLASSIC_BASS),
        ("Snare", Params::CLASSIC_SNARE),
        ("Tom 1", Params::CLASSIC_TOM1),
        ("Tom 2", Params::CLASSIC_TOM2),
        ("Tom 3", Params::CLASSIC_TOM3),
        ("Sub", Params::CLASSIC_SUB),
    ];

    /// Les préréglages du modèle demandé.
    pub const fn presets(model: Model) -> [(&'static str, Params); 6] {
        match model {
            Model::Schematic => Params::PRESETS,
            Model::Classic => Params::PRESETS_CLASSIC,
        }
    }

    /// Copie dont chaque champ est ramené dans sa plage. Une valeur non finie
    /// (NaN, infini) est remplacée par la borne basse.
    pub fn sanitized(&self) -> Params {
        fn c(v: f32, lo: f32, hi: f32) -> f32 {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                lo
            }
        }
        Params {
            model: self.model,
            tone: c(self.tone, 10.0, 5000.0),
            bend: c(self.bend, -4.0, 4.0),
            bend_time: c(self.bend_time, 0.02, 4.0),
            bend_vel: self.bend_vel,
            decay: c(self.decay, TAU_MIN, TAU_MAX),
            cutoff: c(self.cutoff, 20.0, 20_000.0),
            sweep: c(self.sweep, 0.0, 1.0),
            reso: c(self.reso, 0.0, 1.0),
            bal: c(self.bal, 0.0, 1.0),
            click: c(self.click, 0.0, 1.0),
            click_ms: c(self.click_ms, 1.0, 1000.0),
            click_level: c(self.click_level, 0.0, 2.0),
            rim: c(self.rim, 0.0, 3.0),
            rc: self.rc,
            vel_bright: c(self.vel_bright, 0.0, 4.0),
        }
    }
}

impl Default for Params {
    fn default() -> Self {
        Params::TOM1
    }
}

/// Coefficients calculés une fois par frappe.
#[derive(Clone, Copy, Debug, Default)]
struct Coefs {
    d_a: f64,
    d_b: f64,
    d_c: f64,
    d_r: f64,
    tone: f64,
    bend_dev: f64,
    rim_dev: f64,
    cutoff: f64,
    sweep_oct: f64,
    k_res: f64,
    bal: f64,
    drum: f64,
    click_gain: f64,
    vca_out: f64,
    use_rc: bool,
    vel_oct: f64,
    classic: bool,
}

/// Une voix monophonique. Une frappe = un appel à [`Voice::trigger`], puis le
/// son se lit avec [`Voice::process_add`] ou [`Voice::next_sample`] jusqu'à ce
/// que [`Voice::is_active`] repasse à faux.
///
/// Redéclencher une voix encore active se comporte comme le circuit : les
/// enveloppes sont rechargées, l'oscillateur et le filtre continuent sans
/// remise à zéro, et les gains rejoignent leur nouvelle valeur en 0,3 ms
/// environ, sans saut. Une voix par fût suffit. Pour repartir d'un état neuf,
/// appeler [`Voice::reset`] avant.
#[derive(Clone, Debug)]
pub struct Voice {
    sr: f64,
    dt: f64,
    a_rc: f64,
    a_att: f64,
    dc_r: f64,
    choke_coef: f64,
    n_gain: f64,
    fc_max: f64,
    f_max: f64,
    hb: [f64; HB_TAPS],
    rng: u32,

    active: bool,
    /// Frappe lancée sur une voix déjà active : pas de silence initial.
    warm: bool,
    choking: bool,
    choke_gain: f64,
    c: Coefs,
    /// Force de la frappe en cours (0,05 à 1), pour recalculer `c` en cours de route.
    trig: f64,
    /// Le modèle autonome applique la vélocité dans sa VCA finale. Flash Drum
    /// la neutralise car son mixeur applique déjà la force de la frappe.
    velocity_vca: bool,

    /// Index d'entrée suréchantillonné, nombre d'échantillons à synthétiser.
    i: usize,
    n: usize,
    /// Index de sortie, longueur de la frappe en sortie, longueur du fondu final.
    m: usize,
    len_out: usize,
    fade: usize,

    // Cibles des enveloppes (décharges RC).
    xa: f64,
    xb: f64,
    xc: f64,
    xf: f64,
    xr: f64,
    // Niveaux réels, avec attaque lissée.
    eg1: f64,
    eg2: f64,
    vb: f64,
    vf: f64,
    vo: f64,

    phase: f64,
    rc: f64,
    s: [f64; 4],
    fir: [f64; FIR_LEN],
    fir_pos: usize,
    dc_x1: f64,
    dc_y1: f64,
}

/// Fonction de Bessel modifiée d'ordre 0 (fenêtre de Kaiser).
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    for k in 1..40 {
        let q = x / (2.0 * k as f64);
        term *= q * q;
        sum += term;
    }
    sum
}

impl Voice {
    /// Crée une voix inactive pour la fréquence d'échantillonnage donnée.
    pub fn new(sample_rate: f32) -> Self {
        // Demi-bande à 63 coefficients, fenêtre de Kaiser (bêta = 8), gain unité.
        // Plate jusqu'à 20 kHz en sortie 48 kHz, rejet de 80 dB dès 28 kHz.
        let mut hb = [0.0; HB_TAPS];
        let mid = HB_MID as f64;
        let mut sum = 0.0;
        for (j, h) in hb.iter_mut().enumerate() {
            let x = j as f64 - mid;
            let r = x / mid;
            let sinc = if x == 0.0 {
                0.5
            } else {
                (PI * x / 2.0).sin() / (PI * x)
            };
            let w = bessel_i0(HB_BETA * (1.0 - r * r).sqrt()) / bessel_i0(HB_BETA);
            *h = sinc * w;
            sum += sinc * w;
        }
        for h in hb.iter_mut() {
            *h /= sum;
        }

        let mut v = Voice {
            sr: 48_000.0,
            dt: 0.0,
            a_rc: 0.0,
            a_att: 0.0,
            dc_r: 0.0,
            choke_coef: 0.0,
            n_gain: 0.0,
            fc_max: 0.0,
            f_max: 0.0,
            hb,
            rng: 0x9e37_79b9,
            active: false,
            warm: false,
            choking: false,
            choke_gain: 1.0,
            c: Coefs::default(),
            trig: 1.0,
            velocity_vca: true,
            i: 0,
            n: 0,
            m: 0,
            len_out: 0,
            fade: 0,
            xa: 0.0,
            xb: 0.0,
            xc: 0.0,
            xf: 0.0,
            xr: 0.0,
            eg1: 0.0,
            eg2: 0.0,
            vb: 0.0,
            vf: 0.0,
            vo: 0.0,
            phase: 0.0,
            rc: 0.0,
            s: [0.0; 4],
            fir: [0.0; FIR_LEN],
            fir_pos: 0,
            dc_x1: 0.0,
            dc_y1: 0.0,
        };
        v.set_sample_rate(sample_rate);
        v
    }

    /// Change la fréquence d'échantillonnage et arrête la voix.
    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 {
            sample_rate as f64
        } else {
            48_000.0
        };
        let fs = sr * OVERSAMPLING as f64;
        self.sr = sr;
        self.dt = 1.0 / fs;
        self.a_rc = 1.0 - (-2.0 * PI * RC_HZ * self.dt).exp();
        self.a_att = 1.0 - (-self.dt / ATTACK_S).exp();
        self.dc_r = 1.0 - 2.0 * PI * DC_HZ / sr;
        self.choke_coef = (-1.0 / (CHOKE_TAU * sr)).exp();
        // Même densité de bruit à toute fréquence d'échantillonnage.
        self.n_gain = 1.18 * (fs / 96_000.0).sqrt();
        self.fc_max = 0.45 * fs;
        self.f_max = 0.2 * fs;
        self.reset();
    }

    /// Arrête la voix immédiatement (à réserver à l'arrêt du transport).
    pub fn reset(&mut self) {
        self.active = false;
        self.warm = false;
        self.choking = false;
    }

    /// Fixe l'état du générateur de bruit. Sans appel, le bruit continue d'une
    /// frappe à l'autre, comme un générateur analogique qui tourne en continu.
    pub fn set_noise_seed(&mut self, seed: u32) {
        self.rng = if seed == 0 { 0x9e37_79b9 } else { seed };
    }

    /// Vrai tant que la voix produit du son.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Nombre d'échantillons de sortie restant à produire pour la frappe en
    /// cours (zéro si la voix est inactive).
    pub fn remaining_samples(&self) -> usize {
        if self.active {
            (self.len_out + LATENCY_SAMPLES).saturating_sub(self.m)
        } else {
            0
        }
    }

    /// Lance une frappe. `velocity` va de 0 à 1 (vélocité MIDI / 127).
    ///
    /// Ne fait aucune allocation. Coût : quelques `exp`, `ln` et `powf`.
    pub fn trigger(&mut self, params: &Params, velocity: f32) {
        let p = params.sanitized();
        let vel = if velocity.is_finite() {
            velocity as f64
        } else {
            0.0
        };
        let trig = vel.clamp(0.05, 1.0);
        let fs = self.sr * OVERSAMPLING as f64;

        // 1. Enveloppes. Un seul réseau RC : p.decay est sa constante de temps.
        //    Tension d'enveloppe : v(t) = amplitude·exp(-t/tau)
        //    Gain des VCA        : max(0, (charge + K)·exp(-t/tau) - K)
        let tau = p.decay as f64;
        let click_s = p.click_ms as f64 / 1000.0;
        let charge = 0.6 + 0.4 * trig; // frappe forte = son plus long
        let t_end = (tau * ((charge + K_ENV) / K_ENV).ln()).max(click_s) + 0.004;

        self.n = (t_end * fs).ceil() as usize;
        self.len_out = self.n / OVERSAMPLING;
        self.fade = self.len_out.min((0.003 * self.sr).floor() as usize).max(1);
        self.i = 0;
        self.m = 0;

        // Cibles rechargées.
        self.xa = charge + K_ENV;
        self.xc = 1.0 + K_ENV;
        // Enveloppe de bend : tension pure, ou forme à seuil des VCA en modèle classique.
        self.xb = if p.model == Model::Classic { 1.0 + K_ENV } else { 1.0 };
        self.xf = trig;
        self.xr = 1.0;

        self.trig = trig;
        self.c = self.make_coefs(&p, trig);

        // Voix au repos : on part d'un état neuf. Voix encore active : on garde
        // la phase du VCO, le filtre, les filtres de sortie et les niveaux
        // courants des enveloppes, qui rejoignent leurs cibles sans saut.
        self.warm = self.active;
        if !self.warm {
            self.eg1 = 0.0;
            self.eg2 = 0.0;
            self.vb = 0.0;
            self.vf = 0.0;
            self.vo = self.c.vca_out;
            self.phase = 0.0;
            self.rc = 0.0;
            self.s = [0.0; 4];
            self.fir = [0.0; FIR_LEN];
            self.fir_pos = 0;
            self.dc_x1 = 0.0;
            self.dc_y1 = 0.0;
        }
        self.choking = false;
        self.choke_gain = 1.0;
        self.active = true;
    }

    /// Active ou neutralise la VCA finale de vélocité. Le réglage se fait à la
    /// construction de l'adaptateur, jamais au milieu d'un buffer audio.
    pub fn set_velocity_vca(&mut self, enabled: bool) {
        self.velocity_vca = enabled;
    }

    /// Coefficients d'une frappe de force `trig`, à partir des réglages `p`
    /// (déjà ramenés dans leur plage).
    fn make_coefs(&self, p: &Params, trig: f64) -> Coefs {
        let dt = self.dt;
        let ln_env = ((1.0 + K_ENV) / K_ENV).ln();
        let tau = p.decay as f64;
        let tau_b = tau * p.bend_time as f64;
        let tau_c = (p.click_ms as f64 / 1000.0) / ln_env;
        let classic = p.model == Model::Classic;
        let bend_amp = if p.bend_vel { trig } else { 1.0 };
        let rim_amp = (trig - 0.6).max(0.0) / 0.4;
        Coefs {
            d_a: (-dt / tau).exp(),
            d_b: (-dt / tau_b).exp(),
            d_c: (-dt / tau_c).exp(),
            d_r: (-dt / RIM_TAU).exp(),
            tone: p.tone as f64,
            // Écart de hauteur : relatif en Hz (Schematic) ou en octaves (Classic).
            // Cavalier du circuit : enveloppe fixe ou enveloppe qui suit la frappe.
            bend_dev: if classic {
                p.bend as f64 * bend_amp
            } else {
                ((p.bend as f64).exp2() - 1.0) * bend_amp
            },
            // Seulement sur les frappes fortes.
            rim_dev: if classic {
                p.rim as f64 * rim_amp
            } else {
                ((p.rim as f64).exp2() - 1.0) * rim_amp
            },
            cutoff: p.cutoff as f64,
            sweep_oct: SWEEP_OCT * p.sweep as f64,
            // 4 = auto-oscillation
            k_res: 3.8 * p.reso as f64,
            bal: p.bal as f64,
            // Click/Drum ne baisse que le corps
            drum: 1.0 - 0.8 * p.click as f64,
            click_gain: 0.7 * p.click_level as f64,
            // Le modèle autonome conserve sa dynamique d'origine. L'adaptateur
            // Flash Drum neutralise cet étage pour ne pas appliquer la force deux
            // fois (`DrumSynthesizer::velocity_smoothers`).
            vca_out: if self.velocity_vca { trig.powf(1.5) } else { 1.0 },
            use_rc: p.rc,
            // Classic : bruit plus brillant si on tape fort, de façon fixe.
            vel_oct: if classic { p.vel_bright as f64 * trig } else { 0.0 },
            classic,
        }
    }

    /// Applique de nouveaux réglages à la frappe en cours, sans la relancer :
    /// hauteur, filtre, mélange, constantes de temps. Sans effet si la voix est
    /// inactive (le prochain `trigger` lit les réglages).
    pub fn update_params(&mut self, params: &Params) {
        if self.active {
            let p = params.sanitized();
            self.c = self.make_coefs(&p, self.trig);
        }
    }

    /// Éteint la frappe en cours par un fondu d'environ 15 ms, sans clic
    /// (groupe d'exclusion, arrêt du transport). Sans effet sur une voix inactive.
    pub fn choke(&mut self) {
        if self.active {
            self.choking = true;
        }
    }

    #[inline]
    fn noise(&mut self) -> f64 {
        // xorshift32, uniforme dans [-1, 1[
        let mut s = self.rng;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.rng = s;
        s as f64 / 2_147_483_648.0 - 1.0
    }

    /// Un échantillon à la fréquence suréchantillonnée, avant décimation.
    #[inline]
    fn synth(&mut self) -> f64 {
        let c = self.c;
        let dt = self.dt;
        let a = self.a_att;

        self.eg1 += a * ((self.xa - K_ENV).max(0.0) - self.eg1); // VCA corps
        self.eg2 += a * ((self.xc - K_ENV).max(0.0) - self.eg2); // VCA click
        let bend_target = if c.classic { (self.xb - K_ENV).max(0.0) } else { self.xb };
        self.vb += a * (bend_target - self.vb); // enveloppe de bend
        self.vf += a * (self.xf - self.vf); // tension envoyée au filtre (balayage)
        self.vo += a * (c.vca_out - self.vo); // VCA final
        self.xa *= c.d_a;
        self.xb *= c.d_b;
        self.xc *= c.d_c;
        self.xf *= c.d_a;
        self.xr *= c.d_r;

        // 2. VCO triangle à commande linéaire : f = tone·(1 + écart·enveloppe).
        //    Classic : commande en octaves, f = tone·2^(bend·enveloppe)
        let ratio = if c.classic {
            (c.bend_dev * self.vb + c.rim_dev * self.xr).exp2()
        } else {
            1.0 + c.bend_dev * self.vb + c.rim_dev * self.xr
        };
        let f = (c.tone * ratio).clamp(1.0, self.f_max);
        self.phase += f * dt;
        self.phase -= self.phase.floor();
        let mut tri = 4.0 * (self.phase - 0.5).abs() - 1.0;
        tri += 0.08 * (tri * tri - 1.0 / 3.0); // dissymétrie : harmoniques paires
        self.rc += self.a_rc * (tri - self.rc); // RC : triangle arrondi
        let tone = if c.use_rc { self.rc * 1.6 } else { tri };

        // 3. Bruit blanc → VCF 4 pôles (échelle TPT sans retard, contre-réaction saturée)
        //    Schematic : balayage par l'enveloppe de decay ; Classic : par l'enveloppe
        //    de bend, plus l'ouverture fixe selon la frappe.
        let sweep = if c.classic { c.sweep_oct * self.vb + c.vel_oct } else { c.sweep_oct * self.vf };
        let fc = (c.cutoff * sweep.exp2()).min(self.fc_max);
        let g = (PI * fc * dt).tan();
        let gg = g / (1.0 + g);
        let g4 = gg * gg * gg * gg;
        let [s1, s2, s3, s4] = self.s;
        let sig = (1.0 - gg) * (gg * gg * gg * s1 + gg * gg * s2 + gg * s3 + s4);
        let x = self.n_gain * self.noise();
        let u = x - c.k_res * ((g4 * x + sig) / (1.0 + c.k_res * g4)).tanh();
        let v = (u - s1) * gg;
        let y1 = v + s1;
        self.s[0] = y1 + v;
        let v = (y1 - s2) * gg;
        let y2 = v + s2;
        self.s[1] = y2 + v;
        let v = (y2 - s3) * gg;
        let y3 = v + s3;
        self.s[2] = y3 + v;
        let v = (y3 - s4) * gg;
        let y4 = v + s4;
        self.s[3] = y4 + v;
        let nf = 3.0 * y4; // pas de compensation de gain : la résonance creuse le grave

        // 4. Mélange et VCA
        let body = ((1.0 - c.bal) * tone + c.bal * nf) * self.eg1 * c.drum; // VCA corps
        let click = nf * self.eg2 * c.click_gain; // VCA click, niveau fixe
        let sum = (body + click) * self.vo; // VCA final ← force de frappe

        // 5. Ampli de sortie : écrêtage doux
        (1.4 * sum).tanh() * 0.9
    }

    /// Produit l'échantillon de sortie suivant (zéro si la voix est inactive).
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }

        // Deux échantillons suréchantillonnés par échantillon de sortie.
        for _ in 0..OVERSAMPLING {
            let x = if self.i < self.n { self.synth() } else { 0.0 };
            self.fir[self.fir_pos] = x;
            self.fir_pos = (self.fir_pos + 1) & (FIR_LEN - 1);
            self.i += 1;
        }

        let m = self.m;
        self.m += 1;
        if m < LATENCY_SAMPLES && !self.warm {
            return 0.0;
        }

        // 6. Décimation, suppression du continu, fondu final.
        //    Le coefficient central, puis ceux de rang pair : les autres sont nuls.
        let base = self.fir_pos + 1;
        let mut acc = self.hb[HB_MID] * self.fir[(base + HB_MID) & (FIR_LEN - 1)];
        let mut j = 0;
        while j < HB_TAPS {
            acc += self.hb[j] * self.fir[(base + j) & (FIR_LEN - 1)];
            j += 2;
        }
        let mut y = acc - self.dc_x1 + self.dc_r * self.dc_y1;
        self.dc_x1 = acc;
        self.dc_y1 = y;

        if m >= LATENCY_SAMPLES {
            let k = m - LATENCY_SAMPLES;
            if k + self.fade >= self.len_out {
                y *= (self.len_out - 1 - k) as f64 / self.fade as f64;
            }
            if k + 1 >= self.len_out {
                self.active = false;
            }
        }
        if self.choking {
            self.choke_gain *= self.choke_coef;
            y *= self.choke_gain;
            if self.choke_gain < 1.0e-4 {
                self.active = false;
            }
        }
        y as f32
    }

    /// Ajoute le son de la voix dans `out` (mono). Ne touche pas au tampon si
    /// la voix est inactive.
    pub fn process_add(&mut self, out: &mut [f32]) {
        for s in out.iter_mut() {
            if !self.active {
                break;
            }
            *s += self.next_sample();
        }
    }

    /// Rendu hors temps réel d'une frappe complète depuis un état neuf, sans le
    /// retard initial. Alloue un `Vec` : à ne pas appeler depuis le thread audio.
    pub fn render_to_vec(&mut self, params: &Params, velocity: f32) -> Vec<f32> {
        self.reset();
        self.trigger(params, velocity);
        let mut out = Vec::with_capacity(self.len_out);
        for _ in 0..LATENCY_SAMPLES {
            self.next_sample();
        }
        while self.active {
            out.push(self.next_sample());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(p: &Params, vel: f32, sr: f32) -> Vec<f32> {
        let mut v = Voice::new(sr);
        v.set_noise_seed(7);
        v.render_to_vec(p, vel)
    }
    fn peak(v: &[f32]) -> f32 {
        v.iter().fold(0.0f32, |a, s| a.max(s.abs()))
    }
    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|s| s * s).sum::<f32>() / v.len().max(1) as f32).sqrt()
    }
    fn step(v: &[f32]) -> f32 {
        v.windows(2).fold(0.0f32, |a, w| a.max((w[1] - w[0]).abs()))
    }
    fn db(x: f32) -> f32 {
        20.0 * x.max(1.0e-12).log10()
    }

    /// Les douze préréglages : six par modèle.
    fn all_presets() -> Vec<(String, Params)> {
        [Model::Schematic, Model::Classic]
            .into_iter()
            .flat_map(|m| {
                Params::presets(m)
                    .into_iter()
                    .map(move |(n, p)| (format!("{n} {m:?}"), p))
            })
            .collect()
    }

    #[test]
    fn silence_tant_que_rien_n_est_declenche() {
        let mut v = Voice::new(48_000.0);
        let mut buf = [0.0f32; 64];
        v.process_add(&mut buf);
        assert!(buf.iter().all(|s| *s == 0.0));
        assert!(!v.is_active());
        assert_eq!(v.remaining_samples(), 0);
    }

    #[test]
    fn chaque_preset_sonne_puis_se_tait() {
        for (name, p) in all_presets() {
            for sr in [44_100.0, 48_000.0, 96_000.0] {
                let out = render(&p, 1.0, sr);
                assert!(out.iter().all(|s| s.is_finite()), "{name} @ {sr}");
                // La décimation dépasse un peu le plafond de l'écrêteur (0,9).
                assert!(
                    peak(&out) > 0.3 && peak(&out) <= 1.1,
                    "{name} @ {sr} : crête {}",
                    peak(&out)
                );
                assert_eq!(*out.last().unwrap(), 0.0, "{name} @ {sr} : fin non nulle");
                // Une frappe forte s'éteint en 2,23 constantes de temps.
                let secs = out.len() as f32 / sr;
                assert!(secs < 2.3 * p.decay + 0.01, "{name} @ {sr} : {secs} s");
            }
        }
    }

    #[test]
    fn le_decoupage_en_blocs_ne_change_rien() {
        let reference = render(&Params::SNARE, 0.9, 48_000.0);
        for block in [1usize, 7, 64, 512] {
            let mut v = Voice::new(48_000.0);
            v.set_noise_seed(7);
            v.trigger(&Params::SNARE, 0.9);
            let mut out = vec![0.0f32; reference.len() + LATENCY_SAMPLES + block];
            for chunk in out.chunks_mut(block) {
                v.process_add(chunk);
            }
            assert!(!v.is_active());
            assert_eq!(
                &out[LATENCY_SAMPLES..LATENCY_SAMPLES + reference.len()],
                &reference[..],
                "bloc {block}"
            );
        }
    }

    fn crossings_hz(out: &[f32], sr: f32, t0: f32, t1: f32) -> f32 {
        let (a, b) = ((t0 * sr) as usize, (t1 * sr) as usize);
        (a + 1..b)
            .filter(|&i| out[i - 1] < 0.0 && out[i] >= 0.0)
            .count() as f32
            / (t1 - t0)
    }

    #[test]
    fn sans_bend_la_hauteur_est_le_ton() {
        let p = Params {
            bal: 0.0,
            click_level: 0.0,
            bend: 0.0,
            decay: 0.9,
            ..Params::TOM1
        };
        let out = render(&p, 1.0, 48_000.0);
        let hz = crossings_hz(&out, 48_000.0, 0.1, 1.1);
        assert!((hz - p.tone).abs() < 2.0, "{hz} Hz au lieu de {}", p.tone);
    }

    #[test]
    fn le_bend_est_lineaire_en_hz_et_suit_le_decay() {
        // f(t) = tone·(1 + (2^bend - 1)·exp(-t/tau)). Bend d'une octave, tau = 0,5 s :
        // autour de t = tau la hauteur vaut tone·(1 + 1/e) = 314,6 Hz pour 230 Hz.
        let p = Params {
            bal: 0.0,
            click_level: 0.0,
            bend: 1.0,
            bend_vel: false,
            decay: 0.5,
            ..Params::TOM1
        };
        let out = render(&p, 1.0, 48_000.0);
        let hz = crossings_hz(&out, 48_000.0, 0.45, 0.55);
        assert!((hz - 314.6).abs() < 12.0, "{hz} Hz autour de tau");
        let early = crossings_hz(&out, 48_000.0, 0.0, 0.05);
        assert!(early > 420.0 && early < 465.0, "{early} Hz au départ");
    }

    #[test]
    fn une_frappe_forte_est_plus_longue_et_plus_forte() {
        let soft = render(&Params::TOM2, 0.3, 48_000.0);
        let hard = render(&Params::TOM2, 1.0, 48_000.0);
        assert!(hard.len() > soft.len());
        assert!(peak(&hard) > 2.0 * peak(&soft));
    }

    #[test]
    fn le_niveau_du_bruit_ne_depend_pas_de_la_frequence_d_echantillonnage() {
        let p = Params {
            bal: 1.0,
            click: 0.0,
            click_level: 0.0,
            sweep: 0.0,
            cutoff: 1500.0,
            decay: 0.45,
            ..Params::TOM1
        };
        let level = |sr: f32| {
            let out = render(&p, 1.0, sr);
            db(rms(&out[(0.01 * sr) as usize..(0.2 * sr) as usize]))
        };
        let reference = level(48_000.0);
        for sr in [44_100.0, 96_000.0, 192_000.0] {
            assert!(
                (level(sr) - reference).abs() < 1.0,
                "{sr} Hz : {} dB contre {reference}",
                level(sr)
            );
        }
    }

    #[test]
    fn reglages_extremes_ou_invalides_restent_stables() {
        let wild = [
            Params {
                tone: 5000.0,
                bend: 4.0,
                cutoff: 20_000.0,
                sweep: 1.0,
                reso: 1.0,
                decay: 3.0,
                click_ms: 1000.0,
                click_level: 2.0,
                rim: 3.0,
                ..Params::SNARE
            },
            Params {
                tone: 10.0,
                bend: -4.0,
                cutoff: 20.0,
                decay: 0.0,
                click_ms: 1.0,
                bend_time: 0.02,
                ..Params::BASS
            },
            Params {
                tone: f32::NAN,
                bend: f32::INFINITY,
                decay: -1.0,
                cutoff: f32::NEG_INFINITY,
                reso: 50.0,
                click_ms: 0.0,
                ..Params::TOM1
            },
        ];
        for p in wild {
            for vel in [f32::NAN, -1.0, 0.0, 0.5, 1.0, 9.0] {
                for sr in [44_100.0, 192_000.0] {
                    let out = render(&p, vel, sr);
                    assert!(!out.is_empty());
                    assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.5));
                }
            }
        }
    }

    #[test]
    fn un_roulement_recharge_la_voix_sans_trou_ni_empilement() {
        // Frappes toutes les 30 ms sur une seule voix : la crête et le plus
        // grand saut entre échantillons voisins restent ceux d'une frappe isolée.
        let sr = 48_000.0;
        for (name, p) in all_presets() {
            let mut v = Voice::new(sr);
            let solo = v.render_to_vec(&p, 1.0);
            v.reset();
            let mut out = vec![0.0f32; (0.6 * sr) as usize];
            let hop = (0.030 * sr) as usize;
            for (i, chunk) in out.chunks_mut(hop).enumerate() {
                if i < 10 {
                    v.trigger(&p, 1.0);
                }
                v.process_add(chunk);
            }
            assert!(out.iter().all(|s| s.is_finite()), "{name}");
            assert!(
                peak(&out) < 1.15 * peak(&solo),
                "{name} : crête {}",
                peak(&out)
            );
            assert!(
                step(&out) < 1.3 * step(&solo) + 0.05,
                "{name} : saut {}",
                step(&out)
            );
        }

        // Pas de silence inséré au redéclenchement d'un son tenu.
        let mut v = Voice::new(sr);
        v.trigger(&Params::SUB, 1.0);
        for _ in 0..9600 {
            v.next_sample();
        }
        v.trigger(&Params::SUB, 1.0);
        let first: Vec<f32> = (0..LATENCY_SAMPLES).map(|_| v.next_sample()).collect();
        assert!(first.iter().any(|s| s.abs() > 1.0e-2), "{first:?}");
    }

    #[test]
    fn le_redeclenchement_ne_fait_pas_sauter_le_gain() {
        // Ton seul, sans bruit ni click : autour du redéclenchement, le plus grand
        // saut entre deux échantillons ne dépasse pas celui d'une frappe isolée
        // de même force. Un gain qui sauterait d'un coup donnerait bien plus.
        let sr = 48_000.0;
        let p = Params {
            bal: 0.0,
            click: 0.0,
            click_level: 0.0,
            ..Params::TOM2
        };
        for (first, second) in [(1.0f32, 1.0f32), (1.0, 0.3), (0.3, 1.0)] {
            let solo = step(&render(&p, first.max(second), sr));
            let mut v = Voice::new(sr);
            v.trigger(&p, first);
            let mut a = vec![0.0f32; 7_200];
            v.process_add(&mut a);
            v.trigger(&p, second);
            let mut b = vec![0.0f32; 480];
            v.process_add(&mut b);
            let joined: Vec<f32> = a[a.len() - 2..].iter().chain(b.iter()).copied().collect();
            assert!(
                step(&joined) < 1.5 * solo + 0.01,
                "{first} puis {second} : saut {} contre {solo} en frappe isolée",
                step(&joined)
            );
        }
    }

    #[test]
    fn une_frappe_douce_apres_une_forte_garde_son_niveau() {
        let sr = 48_000.0;
        let solo = render(&Params::TOM2, 0.3, sr);
        let mut v = Voice::new(sr);
        v.set_noise_seed(7);
        v.trigger(&Params::TOM2, 1.0);
        let mut a = vec![0.0f32; 12_000];
        v.process_add(&mut a);
        v.trigger(&Params::TOM2, 0.3);
        let mut b = vec![0.0f32; 12_000];
        v.process_add(&mut b);
        // On laisse 5 ms à la queue de la frappe forte pour s'effacer.
        let gap = (db(peak(&b[240..])) - db(peak(&solo))).abs();
        assert!(gap < 2.0, "écart de {gap} dB");
    }

    #[test]
    fn choke_eteint_la_voix_rapidement() {
        let sr = 48_000.0;
        let mut v = Voice::new(sr);
        v.trigger(&Params::SUB, 1.0);
        for _ in 0..4800 {
            v.next_sample();
        }
        assert!(v.is_active());
        v.choke();
        let mut n = 0;
        while v.is_active() {
            v.next_sample();
            n += 1;
        }
        assert!(n < (0.04 * sr) as usize, "{n} échantillons");
    }

    /// [356] The standalone engine remains sample-aligned with the JavaScript
    /// model supplied with `sdsv-voice` 0.2. Flash Drum's velocity-VCA bypass
    /// is deliberately not enabled here: these tests pin the original model.
    fn check_parity(name: &str, bytes: &[u8], params: &Params, velocity: f32, sr: f32, seed: u32) {
        let reference: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let mut voice = Voice::new(sr);
        voice.set_noise_seed(seed);
        let out = voice.render_to_vec(params, velocity);
        assert_eq!(out.len(), reference.len(), "{name}: length");
        let mut worst = 0.0f32;
        let mut at = 0;
        for (i, (a, b)) in out.iter().zip(&reference).enumerate() {
            let d = (a - b).abs();
            if d > worst {
                worst = d;
                at = i;
            }
        }
        assert!(worst < 1.0e-4, "{name}: error {worst} at sample {at}");
    }

    #[test]
    fn javascript_parity_at_44_48_and_96_khz() {
        check_parity("bass 48k", include_bytes!("../../tests/fixtures/sdsv/bass_v100_48k.f32"), &Params::BASS, 1.0, 48_000.0, 1);
        check_parity("snare 48k", include_bytes!("../../tests/fixtures/sdsv/snare_v100_48k.f32"), &Params::SNARE, 1.0, 48_000.0, 2);
        check_parity("snare 44.1k", include_bytes!("../../tests/fixtures/sdsv/snare_v040_44k.f32"), &Params::SNARE, 0.4, 44_100.0, 4);
        check_parity("tom1 48k", include_bytes!("../../tests/fixtures/sdsv/tom1_v085_48k.f32"), &Params::TOM1, 0.85, 48_000.0, 3);
        check_parity("tom1 96k", include_bytes!("../../tests/fixtures/sdsv/tom1_v085_96k.f32"), &Params::TOM1, 0.85, 96_000.0, 3);
        // sdsv-voice 0.3: the Classic model.
        check_parity("classic bass 48k", include_bytes!("../../tests/fixtures/sdsv/classic_bass_v100_48k.f32"), &Params::CLASSIC_BASS, 1.0, 48_000.0, 5);
        check_parity("classic tom1 48k", include_bytes!("../../tests/fixtures/sdsv/classic_tom1_v085_48k.f32"), &Params::CLASSIC_TOM1, 0.85, 48_000.0, 6);
        check_parity("classic snare 44.1k", include_bytes!("../../tests/fixtures/sdsv/classic_snare_v100_44k.f32"), &Params::CLASSIC_SNARE, 1.0, 44_100.0, 7);
    }

    #[test]
    fn en_modele_classique_le_bend_est_en_octaves_et_retombe_sur_le_ton() {
        // f(t) = tone·2^(bend·e(t)), e(t) = max(0, 1,12·exp(-t/tau) - 0,12).
        // Bend d'une octave, tau = 0,5 s : autour de t = tau, e = 0,292 et f = 281,6 Hz.
        let p = Params {
            model: Model::Classic,
            bal: 0.0,
            click_level: 0.0,
            bend: 1.0,
            bend_time: 1.0,
            bend_vel: false,
            decay: 0.5,
            ..Params::CLASSIC_TOM1
        };
        let out = render(&p, 1.0, 48_000.0);
        let hz = crossings_hz(&out, 48_000.0, 0.45, 0.55);
        assert!((hz - 281.6).abs() < 12.0, "{hz} Hz autour de tau");
        // L'enveloppe à seuil s'annule à 2,23 tau : la hauteur est alors le ton.
        let p = Params {
            bend_time: 0.3,
            decay: 0.9,
            ..p
        };
        let out = render(&p, 1.0, 48_000.0);
        let late = crossings_hz(&out, 48_000.0, 0.8, 1.8);
        assert!((late - p.tone).abs() < 2.0, "{late} Hz en fin de son");
    }

    #[test]
    fn les_deux_modeles_different_et_vel_bright_ne_joue_qu_en_classique() {
        let sr = 48_000.0;
        let base = Params::TOM1;
        let a = render(&base, 1.0, sr);
        let b = render(
            &Params {
                vel_bright: 3.0,
                ..base
            },
            1.0,
            sr,
        );
        assert_eq!(a, b, "vel_bright doit être ignoré en modèle Schematic");

        let classic = Params {
            model: Model::Classic,
            ..base
        };
        let c = render(&classic, 1.0, sr);
        let d = render(
            &Params {
                vel_bright: 3.0,
                ..classic
            },
            1.0,
            sr,
        );
        assert_ne!(a, c, "les deux modèles doivent donner un signal différent");
        assert_ne!(c, d, "vel_bright doit agir en modèle Classic");
        assert_eq!(Params::default().model, Model::Schematic);
    }

    #[test]
    fn changer_de_modele_entre_deux_frappes_ne_fait_pas_sauter_le_gain() {
        // Ton seul : on redéclenche une voix qui sonne encore, dans l'autre modèle.
        let sr = 48_000.0;
        let strip = |p: Params| Params {
            bal: 0.0,
            click: 0.0,
            click_level: 0.0,
            ..p
        };
        let (a_p, b_p) = (strip(Params::TOM2), strip(Params::CLASSIC_TOM2));
        for (first, second) in [(a_p, b_p), (b_p, a_p)] {
            let solo = step(&render(&first, 1.0, sr)).max(step(&render(&second, 1.0, sr)));
            let mut v = Voice::new(sr);
            v.trigger(&first, 1.0);
            let mut a = vec![0.0f32; 7_200];
            v.process_add(&mut a);
            v.trigger(&second, 1.0);
            let mut b = vec![0.0f32; 4_800];
            v.process_add(&mut b);
            let joined: Vec<f32> = a[a.len() - 2..].iter().chain(b.iter()).copied().collect();
            assert!(joined.iter().all(|s| s.is_finite()));
            assert!(
                step(&joined) < 1.5 * solo + 0.01,
                "saut {} contre {solo}",
                step(&joined)
            );
        }
    }
}
