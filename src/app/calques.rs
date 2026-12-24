//! Les calques des éditeurs de profil (1.70) et de réseau (1.80) : la lecture
//! des photos de `Briques/calques` (demandée ici, faite par la boucle de rendu
//! avant l'image suivante, quelques-unes gardées en mémoire), et la rubrique
//! Calque commune aux deux éditeurs.

use super::*;
use crate::calque::{Calque, P};

/// Les photos gardées en mémoire au plus.
const PHOTOS_MAX: usize = 6;

/// Les opacités proposées.
const OPACITES: [f64; 4] = [0.25, 0.5, 0.75, 1.0];

/// Un geste de la rubrique Calque.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum GesteCalque {
    /// Ouvrir ou fermer la liste des photos.
    Liste(bool),
    Choisir(String),
    Retirer,
    Opacite(f64),
    Masquer(bool),
    /// Un quart de tour dans le sens direct, autour du centre de la photo.
    Tourner,
    /// Retourner la photo (gauche ↔ droite).
    Miroir,
    Cadrer,
    /// Commencer (vrai) ou annuler le calage.
    Caler(bool),
    Horizontale(bool),
    Origine(bool),
    Deplacer(bool),
}

/// Ce que la rubrique Calque montre.
pub(super) struct EtatCalque<'a> {
    pub calque: Option<&'a Calque>,
    /// Une note sur la lecture de la photo (en cours, en échec).
    pub lecture: Option<String>,
    /// Le calage en cours : ses points A et B déjà placés.
    pub calage: Option<&'a [P]>,
    pub horizontale: bool,
    pub origine: bool,
    pub deplacer: bool,
    pub masque: bool,
    /// La liste des photos, ouverte.
    pub liste: Option<&'a [String]>,
}

/// La rubrique Calque dans le corps `b` : liens `lien(0..10)`, champ de la
/// distance du calage `champ` (clés `cle`), pour l'objet `objet`.
#[allow(clippy::too_many_arguments)]
pub(super) fn corps_calque(cx: &mut Cx, b: &mut Body, saisie: &mut Option<Saisie>, clavier: &mut Clavier, nouvelle: &mut Option<Saisie>, lien: impl Fn(usize) -> Id, cle: impl Fn(usize) -> Id, champ: Champ, objet: &str, e: EtatCalque) -> Option<GesteCalque> {
    let mut geste = None;
    match e.calque {
        None => {
            if e.liste.is_none() && cx.liens(b, lien(0), &["Calque…"]).is_some() {
                geste = Some(GesteCalque::Liste(true));
            }
        }
        Some(cq) => {
            cx.note(b, &format!("Calque : {}{} · {} mm de large", cq.fichier, if cq.miroir { " (retourné)" } else { "" }, fr((cq.largeur * 10.0).round() / 10.0)));
            if let Some(n) = &e.lecture {
                cx.note(b, n);
            }
            match e.calage.map(|l| l.len()) {
                Some(n) if n < 2 => {
                    cx.note(b, if n == 0 { "Calage : toucher le point A sur la photo." } else { "Calage : toucher le point B." });
                    if cx.liens(b, lien(1), &["Annuler le calage"]).is_some() {
                        geste = Some(GesteCalque::Caler(false));
                    }
                }
                Some(_) => {
                    let l = e.calage.unwrap_or_default();
                    let vu = (l[1][0] - l[0][0]).hypot(l[1][1] - l[0][1]);
                    cx.note(b, "A et B se glissent au doigt. Leur distance réelle :");
                    rangee_champs(cx, b, saisie, clavier, nouvelle, cle, "en mm", vec![(champ, fr((vu * 100.0).round() / 100.0))], 0, objet);
                    let t = [if e.horizontale { "[A–B horizontal]" } else { "A–B horizontal" }, if e.origine { "[A sur l'origine]" } else { "A sur l'origine" }];
                    match cx.choix(b, lien(2), &t) {
                        Some(0) => geste = Some(GesteCalque::Horizontale(!e.horizontale)),
                        Some(_) => geste = Some(GesteCalque::Origine(!e.origine)),
                        None => {}
                    }
                    if cx.liens(b, lien(3), &["Annuler le calage"]).is_some() {
                        geste = Some(GesteCalque::Caler(false));
                    }
                }
                None => {
                    let t: Vec<String> = OPACITES
                        .iter()
                        .map(|x| {
                            let s = format!("{} %", (x * 100.0).round());
                            if (x - cq.opacite).abs() < 1e-9 { format!("[{s}]") } else { s }
                        })
                        .collect();
                    if let Some(k) = cx.choix(b, lien(4), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                        geste = Some(GesteCalque::Opacite(OPACITES[k]));
                    }
                    // Les actions en accent, les bascules (Déplacer, Miroir) à part
                    match cx.liens(b, lien(5), &["Caler", "Tourner d'un quart"]) {
                        Some(0) => geste = Some(GesteCalque::Caler(true)),
                        Some(_) => geste = Some(GesteCalque::Tourner),
                        None => {}
                    }
                    match cx.choix(b, lien(9), &[if e.deplacer { "[Déplacer]" } else { "Déplacer" }, if cq.miroir { "[Miroir]" } else { "Miroir" }]) {
                        Some(0) => geste = Some(GesteCalque::Deplacer(!e.deplacer)),
                        Some(_) => geste = Some(GesteCalque::Miroir),
                        None => {}
                    }
                    match cx.liens(b, lien(6), &[if e.masque { "Montrer" } else { "Masquer" }, "Cadrer", "Changer…", "Retirer"]) {
                        Some(0) => geste = Some(GesteCalque::Masquer(!e.masque)),
                        Some(1) => geste = Some(GesteCalque::Cadrer),
                        Some(2) => geste = Some(GesteCalque::Liste(e.liste.is_none())),
                        Some(_) => geste = Some(GesteCalque::Retirer),
                        None => {}
                    }
                    if e.deplacer {
                        cx.note(b, "Un doigt glisse la photo ; deux doigts gardent la vue.");
                    }
                }
            }
        }
    }
    if let Some(l) = e.liste {
        if l.is_empty() {
            cx.note(b, "Aucune photo : déposer des images (jpg, png, webp) dans Briques/calques.");
        } else {
            cx.note(b, "Photos de Briques/calques :");
            if let Some(k) = cx.liens(b, lien(7), &l.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                geste = Some(GesteCalque::Choisir(l[k].clone()));
            }
        }
        if cx.liens(b, lien(8), &["Fermer la liste"]).is_some() {
            geste = Some(GesteCalque::Liste(false));
        }
    }
    geste
}

/// La boîte (min, max) de points du plan.
pub(super) fn boite_plan(l: &[P]) -> Option<(P, P)> {
    let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
    for q in l {
        for i in 0..2 {
            min[i] = min[i].min(q[i]);
            max[i] = max[i].max(q[i]);
        }
    }
    (!l.is_empty()).then_some((min, max))
}

impl App {
    /// Les photos du dossier des calques.
    pub(super) fn lister_calques(&self) -> Result<Vec<String>, String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).calques()
    }

    /// La photo `nom`, si elle est lue.
    pub(super) fn photo_de(&self, nom: &str) -> Option<Arc<Photo>> {
        self.calque_photos.iter().find(|p| p.fichier == nom).cloned()
    }

    /// Une note sur la lecture de la photo `nom` : en cours, ou son échec.
    pub(super) fn lecture_calque(&self, nom: &str) -> Option<String> {
        if let Some(e) = self.calque_echecs.iter().find(|e| e.0 == nom) {
            return Some(format!("{} : {}.", e.0, e.1));
        }
        (self.photo_de(nom).is_none()).then(|| "Lecture de la photo…".to_string())
    }

    /// Oublie l'échec de lecture de `nom`, pour la relire.
    pub(super) fn oublier_echec(&mut self, nom: &str) {
        self.calque_echecs.retain(|e| e.0 != nom);
    }

    /// Demande la lecture de la photo `nom` si elle n'est ni lue, ni en échec :
    /// la boucle de rendu en lit une avant l'image suivante (les autres
    /// attendent leur tour).
    pub(super) fn demander_photo(&mut self, nom: &str) {
        if self.photo_de(nom).is_some() || self.calque_echecs.iter().any(|e| e.0 == nom) || self.calque_demande.is_some() {
            return;
        }
        let Some(d) = self.dossier.clone() else { return };
        self.calque_demande = Some((nom.to_string(), Stock::new(d).dossier_calques().join(nom)));
        self.image_de_plus = true;
    }

    /// Le chemin de la photo à lire, s'il y en a une de demandée.
    pub fn calque_a_lire(&self) -> Option<PathBuf> {
        self.calque_demande.as_ref().map(|d| d.1.clone())
    }

    /// La photo demandée, lue (largeur, hauteur, RGBA) ou non.
    pub fn calque_lu(&mut self, r: Option<(usize, usize, Vec<u8>)>) {
        let Some((fichier, _)) = self.calque_demande.take() else { return };
        match r {
            Some((w, h, rgba)) => {
                self.calque_num += 1;
                self.calque_photos.retain(|p| p.fichier != fichier);
                self.calque_photos.push(Arc::new(Photo { fichier, w, h, rgba, num: self.calque_num }));
                if self.calque_photos.len() > PHOTOS_MAX {
                    self.calque_photos.remove(0);
                }
            }
            None => self.calque_echecs.push((fichier, "photo absente ou illisible".into())),
        }
        self.image_de_plus = true;
    }

    /// Les photos lues, pour les textures du rendu.
    pub fn photos(&self) -> &[Arc<Photo>] {
        &self.calque_photos
    }
}
