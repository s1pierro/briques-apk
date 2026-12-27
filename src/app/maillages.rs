//! Le mode Maillage (5.10) : examiner et nettoyer un maillage de la
//! bibliothèque (`crate::maille`), tel qu'un fichier OBJ l'a donné. La vue 3D en
//! haut montre chaque face des deux côtés (le dessous en ocre, vu par un trou),
//! les arêtes de bord en rouge et celles de trois faces ou plus en bleu ; sous
//! la vue, le bilan et les nettoyages, chacun un lien. On modifie une copie de
//! travail, qu'on enregistre ou abandonne ; un volume fermé devient une brique.
//!
//! La bibliothèque est dans le panneau Profils, réseaux et maillages, avec
//! l'import des fichiers OBJ de `Briques/import`.

use super::*;
use crate::maille::{self, Bilan, Maille};

const CORPS_MAILLAGE: Id = id("corps-maillage");
const LIENS_MAILLAGE: Id = id("liens-maillage");
const PANNEAU_MAILLAGES: Id = id("panneau-maillages");
const CHAMPS_MAILLAGE: Id = id("champs-maillage");
const RECADRER_MAILLAGE: Id = id("recadrer-maillage");

/// La copie de travail du maillage choisi, son bilan et ce que la vue en
/// dessine (refaits à chaque changement).
pub(super) struct CopieMaille {
    pub maille: Maille,
    pub modifie: bool,
    pub bilan: Bilan,
    pub affichage: Arc<crate::csg::Maillage>,
}

impl CopieMaille {
    pub fn new(maille: Maille, modifie: bool) -> CopieMaille {
        let bilan = maille.bilan();
        let affichage = Arc::new(maille::affichage(&maille));
        CopieMaille { maille, modifie, bilan, affichage }
    }
}

/// Un nettoyage, ou tous.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Nettoyage {
    /// Les sommets à moins de cette distance (mm) les uns des autres.
    Souder(f64),
    Degeneres,
    Replis,
    /// Les morceaux de moins de cette part du plus gros.
    Ilots(f64),
    /// Les trous d'au plus ce nombre d'arêtes.
    Trous(usize),
    Orienter,
    Tout,
}

enum GesteMaillage {
    Nettoyer(Nettoyage),
    Enregistrer,
    Abandonner,
    Brique,
    Recadrer,
    Choisir(String),
    Importer(String),
    Unite(usize),
    DeplierImport,
}

/// Une ligne de résumé : triangles, ouvert ou fermé.
fn resume(m: &Maille) -> String {
    resume_bilan(&m.bilan())
}

fn resume_bilan(b: &Bilan) -> String {
    let n = b.triangles;
    format!("{n} triangle{} · {}", if n > 1 { "s" } else { "" }, if b.ferme() { "fermé" } else if b.bords > 0 { "ouvert" } else { "à reprendre" })
}

/// Les dimensions d'un bilan, en mm.
fn dimensions(b: &Bilan) -> String {
    b.boite.map_or("vide".into(), |(lo, hi)| format!("{} × {} × {} mm", fr(((hi[0] - lo[0]) * 10.0).round() / 10.0), fr(((hi[1] - lo[1]) * 10.0).round() / 10.0), fr(((hi[2] - lo[2]) * 10.0).round() / 10.0)))
}

impl App {
    pub(super) fn bibliotheque_maillages(&self) -> Vec<Arc<Maille>> {
        self.catalogue.as_ref().map(|c| c.maillages.clone()).unwrap_or_default()
    }

    /// Le résumé d'un maillage de la bibliothèque, gardé : son bilan coûte trop
    /// pour être refait à chaque image.
    fn resume_de(&mut self, m: &Maille) -> String {
        let cle = (m.id.clone(), m.triangles.len(), m.sommets.len());
        if let Some((_, r)) = self.maille_resumes.iter().find(|(k, _)| *k == cle) {
            return r.clone();
        }
        let r = resume(m);
        self.maille_resumes.retain(|(k, _)| k.0 != m.id);
        self.maille_resumes.push((cle, r.clone()));
        r
    }

    /// Choisit le maillage `id` (rien : aucun) ; refusé tant que la copie de
    /// travail d'un autre a des modifications.
    fn choisir_maille(&mut self, id: Option<String>) -> Result<(), String> {
        let actuel = self.maille_copie.as_ref().map(|c| c.maille.id.clone());
        if actuel == id {
            return Ok(());
        }
        if let Some(c) = self.maille_copie.as_ref().filter(|c| c.modifie) {
            return Err(format!("« {} » a des modifications : Enregistrer ou Abandonner d'abord", c.maille.nom));
        }
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.maille_copie = match &id {
            Some(id) => Some(CopieMaille::new(self.bibliotheque_maillages().iter().find(|m| &m.id == id).map(|m| m.as_ref().clone()).ok_or(format!("maillage inconnu : {id}"))?, false)),
            None => None,
        };
        self.jeter_maille = false;
        Ok(())
    }

    /// Écrit le maillage dans la bibliothèque et l'y remplace.
    fn garder_maille(&mut self, m: Maille) -> Result<(), String> {
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        Stock::new(dossier).enregistrer_maillage(&m)?;
        let c = self.catalogue.as_mut().ok_or("catalogue non lu")?;
        let m = Arc::new(m);
        match c.maillages.iter_mut().find(|x| x.id == m.id) {
            Some(x) => *x = m,
            None => c.maillages.push(m),
        }
        Ok(())
    }

    fn enregistrer_maille(&mut self) -> Result<String, String> {
        let m = self.maille_copie.as_ref().map(|c| c.maille.clone()).ok_or("aucun maillage choisi")?;
        self.garder_maille(m.clone())?;
        if let Some(c) = self.maille_copie.as_mut() {
            c.modifie = false;
        }
        Ok(format!("« {} » enregistré.", m.nom))
    }

    fn abandonner_maille(&mut self) -> Result<String, String> {
        let id = self.maille_copie.as_ref().map(|c| c.maille.id.clone()).ok_or("aucun maillage choisi")?;
        let m = self.bibliotheque_maillages().iter().find(|m| m.id == id).map(|m| m.as_ref().clone()).ok_or(format!("maillage {id} absent de la bibliothèque"))?;
        if !self.valider_saisie() {
            self.saisie = None;
        }
        self.maille_copie = Some(CopieMaille::new(m, false));
        Ok("Modifications abandonnées.".into())
    }

    /// Une copie du maillage choisi, enregistrée et choisie.
    fn copier_maille(&mut self) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        if c.modifie {
            return Err("Enregistrer ou Abandonner les modifications avant de copier".into());
        }
        let mut m = c.maille.clone();
        m.id = format!("ma-{}", base36(maintenant_ms()));
        m.nom = format!("{} (copie)", m.nom);
        let id = m.id.clone();
        self.garder_maille(m)?;
        self.choisir_maille(Some(id.clone()))?;
        Ok(id)
    }

    /// Met le maillage choisi à la corbeille.
    fn supprimer_maille(&mut self) -> Result<String, String> {
        let m = self.maille_copie.as_ref().map(|c| c.maille.clone()).ok_or("aucun maillage choisi")?;
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let dest = Stock::new(dossier).jeter_maillage(&m.id)?;
        if let Some(c) = self.catalogue.as_mut() {
            c.maillages.retain(|x| x.id != m.id);
        }
        self.maille_copie = None;
        self.jeter_maille = false;
        Ok(format!("« {} » mis à la corbeille ({})", m.nom, dest.display()))
    }

    /// Un fichier OBJ de `Briques/import`, lu dans l'unité choisie, devient un
    /// maillage de la bibliothèque, choisi aussitôt.
    fn importer_maille(&mut self, fichier: &str) -> Result<String, String> {
        if self.maille_copie.as_ref().is_some_and(|c| c.modifie) {
            return Err("le maillage choisi a des modifications : Enregistrer ou Abandonner d'abord".into());
        }
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let chemin = crate::import::dossier(&dossier).join(fichier);
        let texte = std::fs::read_to_string(&chemin).map_err(|e| format!("lecture de {} impossible ({e})", chemin.display()))?;
        let (unite, mm) = maille::UNITES[self.maille_unite.min(maille::UNITES.len() - 1)];
        let nom = fichier.strip_suffix(".obj").or(fichier.strip_suffix(".OBJ")).unwrap_or(fichier);
        let id = format!("ma-{}", base36(maintenant_ms()));
        let m = maille::depuis_obj(&texte, &id, nom, fichier, mm).map_err(|e| format!("{fichier} : {e}"))?;
        let r = resume(&m);
        self.garder_maille(m)?;
        self.choisir_maille(Some(id.clone()))?;
        self.maille_import = false;
        Ok(format!("{fichier} importé en {unite} : {r}."))
    }

    /// Applique un nettoyage à la copie de travail ; rend ce qu'il a fait.
    fn nettoyer_maille(&mut self, n: Nettoyage) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        let mut m = c.maille.clone();
        let s = |n: usize| if n > 1 { "s" } else { "" };
        let fait: Vec<String> = match n {
            Nettoyage::Souder(tol) => {
                let k = m.souder(tol);
                vec![format!("{k} sommet{} soudé{} (à {} mm près)", s(k), s(k), fr(tol))]
            }
            Nettoyage::Degeneres => {
                let (a, b) = m.retirer_degeneres();
                vec![format!("{a} triangle{} dégénéré{} et {b} en double retiré{}", s(a), s(a), s(a + b))]
            }
            Nettoyage::Replis => {
                let k = m.retirer_replis();
                vec![format!("{k} triangle{} de repli retiré{}", s(k), s(k))]
            }
            Nettoyage::Ilots(part) => {
                let (a, b) = m.retirer_ilots(part);
                vec![format!("{a} îlot{} retiré{} ({b} triangle{})", s(a), s(a), s(b))]
            }
            Nettoyage::Trous(max) => {
                let (a, b) = m.boucher_trous(max);
                vec![format!("{a} trou{} d'au plus {max} arêtes bouché{} ({b} triangle{})", s(a), s(a), s(b))]
            }
            Nettoyage::Orienter => {
                let k = m.reorienter();
                vec![format!("{k} triangle{} retourné{}", s(k), s(k))]
            }
            Nettoyage::Tout => m.tout_nettoyer(),
        };
        let change = m != c.maille;
        if change {
            self.maille_copie = Some(CopieMaille::new(m, true));
        }
        Ok(if fait.is_empty() || !change { "Rien à faire.".into() } else { format!("{}.", fait.join(" ; ")) })
    }

    /// Une brique neuve faite du maillage choisi, s'il est fermé.
    fn brique_de_maille(&mut self) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        let nom = c.maille.nom.clone();
        let m = c.maille.vers_brique()?;
        let mut graine = self.graine;
        let mut arbre = Arbre { racine: String::new(), etapes: Vec::new(), maillages: Vec::new(), procedures: Vec::new(), profils: Vec::new(), reseaux: Vec::new() };
        structure::ajouter_maillage(&mut arbre, m, &nom, &mut graine)?;
        self.graine = graine;
        self.creer_brique(&nom, arbre)
    }

    /// Le nom du maillage choisi (l'étape de la saisie : son id).
    pub(super) fn modifier_maille(&mut self, id: &str, texte: &str) -> Result<(), String> {
        let c = self.maille_copie.as_mut().filter(|c| c.maille.id == id).ok_or("ce maillage n'est plus choisi")?;
        let t = texte.trim();
        if t.is_empty() {
            return Err("un maillage a besoin d'un nom".into());
        }
        if c.maille.nom != t {
            c.maille.nom = t.to_string();
            c.modifie = true;
        }
        Ok(())
    }

    /// Ce que la vue d'une cellule Maillage dessine.
    pub(super) fn objets_maillage(&self) -> Vec<(Arc<crate::csg::Maillage>, Mat4, f32)> {
        self.maille_copie.as_ref().map(|c| vec![(c.affichage.clone(), math::scale(1.0), 1.0)]).unwrap_or_default()
    }

    /// La clé de cadrage d'une cellule Maillage : elle se cadre à chaque
    /// nouveau maillage choisi.
    pub(super) fn contenu_cadre_maillage(&self) -> Option<String> {
        self.maille_copie.as_ref().map(|c| format!("maillage:{}", c.maille.id))
    }

    fn geste_maillage(&mut self, f: CelluleId, g: GesteMaillage) -> Result<String, String> {
        match g {
            GesteMaillage::Nettoyer(n) => self.nettoyer_maille(n),
            GesteMaillage::Enregistrer => self.enregistrer_maille(),
            GesteMaillage::Abandonner => self.abandonner_maille(),
            GesteMaillage::Brique => self.brique_de_maille(),
            GesteMaillage::Recadrer => {
                self.cadrer(f);
                Ok(String::new())
            }
            GesteMaillage::Choisir(id) => self.choisir_maille(Some(id)).map(|_| String::new()),
            GesteMaillage::Importer(fichier) => self.importer_maille(&fichier),
            GesteMaillage::Unite(k) => {
                self.maille_unite = k;
                Ok(String::new())
            }
            GesteMaillage::DeplierImport => {
                self.maille_import = !self.maille_import;
                if self.maille_import {
                    if let Some(d) = &self.dossier {
                        self.import_fichiers = crate::import::fichiers(d);
                    }
                }
                Ok(String::new())
            }
        }
    }

    /// L'import des fichiers OBJ : l'unité du fichier, puis la liste de
    /// `Briques/import` (toucher un fichier l'importe).
    fn rubrique_import_maille(&self, cx: &mut Cx, b: &mut Body, base: Id) -> Option<GesteMaillage> {
        let mut g = None;
        let u: Vec<String> = maille::UNITES.iter().enumerate().map(|(k, (n, _))| if k == self.maille_unite { format!("[{n}]") } else { n.to_string() }).collect();
        cx.note(b, "Unité du fichier :");
        if let Some(k) = cx.choix_serres(b, sub_id(base, 1), &u.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            g = Some(GesteMaillage::Unite(k));
        }
        if self.import_fichiers.is_empty() {
            cx.note(b, "Aucun fichier OBJ dans Briques/import.");
        }
        for (i, f) in self.import_fichiers.iter().enumerate() {
            if cx.ligne_double(b, sub_id(base, 100 + i), f, None, "importer", false) {
                g = Some(GesteMaillage::Importer(f.clone()));
            }
        }
        g
    }

    /// Une cellule Maillage : la vue en haut, le bilan et les nettoyages en bas.
    pub(super) fn contenu_maillage(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        let dp = cx.dp;
        let col = cx.couleurs();
        let (zone, corps) = reseaux::zones_reseau(c);
        let lien = |k: usize| sub_id(LIENS_MAILLAGE, f as usize * 10_000 + k);
        let mut geste: Option<GesteMaillage> = None;
        let Some(copie) = self.maille_copie.as_ref() else {
            // Rien de choisi : la bibliothèque et l'import, sur toute la cellule
            let mut b = cx.body(sub_id(CORPS_MAILLAGE, f as usize), c, &self.scrolls);
            cx.section(&mut b, "MAILLAGE");
            if let Some(x) = &self.avis_maillages {
                cx.note(&mut b, x);
            }
            cx.note(&mut b, "Aucun maillage choisi : en toucher un ci-dessous, ou importer un fichier OBJ.");
            let liste = self.bibliotheque_maillages();
            let resumes: Vec<String> = liste.iter().map(|x| self.resume_de(x)).collect();
            for (i, x) in liste.iter().enumerate() {
                if cx.ligne_double(&mut b, lien(100 + i), &x.nom, None, &resumes[i], false) {
                    geste = Some(GesteMaillage::Choisir(x.id.clone()));
                }
            }
            if cx.section_lien(&mut b, lien(2), "IMPORTER UN OBJ", if self.maille_import { "Replier" } else { "Déplier" }) {
                geste = Some(GesteMaillage::DeplierImport);
            }
            if self.maille_import {
                if let Some(g) = self.rubrique_import_maille(cx, &mut b, lien(3_000)) {
                    geste = Some(g);
                }
            }
            cx.body_end(b, &mut self.scrolls);
            if let Some(g) = geste {
                self.active = f;
                match self.geste_maillage(f, g) {
                    Ok(m) => self.avis_maillages = (!m.is_empty()).then_some(m),
                    Err(x) => self.avis_maillages = Some(x),
                }
            }
            return;
        };
        let (nom, bilan, modifie) = (copie.maille.nom.clone(), copie.bilan.clone(), copie.modifie);
        // La légende des teintes, en bas à gauche de la vue
        let (h, marge) = ((cx.commande() * 0.8).round(), cx.ecart());
        if zone.h > 3.0 * h {
            let mut x = zone.x + marge;
            let y = zone.bottom() - marge - 8.0 * dp;
            for (t, teinte) in [("bord", maille::TEINTES[2]), ("3 faces et plus", maille::TEINTES[3]), ("dessous", maille::TEINTES[1])] {
                let c: Color = [(teinte[0] * 255.0) as u8, (teinte[1] * 255.0) as u8, (teinte[2] * 255.0) as u8, 255];
                cx.dl.rrect(Rect::new(x, y - 5.0 * dp, 10.0 * dp, 10.0 * dp), 2.0 * dp, c);
                x += 14.0 * dp;
                cx.text_at(x, y, t, 12.0, col.pale);
                x += cx.mesure(t, 12.0) + 12.0 * dp;
            }
        }
        if zone.h > h + 2.0 * marge && zone.w > h + 2.0 * marge && cx.icone_discrete(sub_id(RECADRER_MAILLAGE, f as usize), coin(zone, 0, h, marge), Icon::Cadrer) {
            geste = Some(GesteMaillage::Recadrer);
        }
        let mut b = cx.body(sub_id(CORPS_MAILLAGE, f as usize), corps, &self.scrolls);
        match cx.entete_copie(&mut b, lien(1), &nom, modifie) {
            Some(true) => geste = Some(GesteMaillage::Enregistrer),
            Some(false) => geste = Some(GesteMaillage::Abandonner),
            None => {}
        }
        if let Some(x) = &self.avis_maillages {
            cx.note(&mut b, x);
        }
        let n = bilan.composantes;
        cx.note(&mut b, &format!("{} triangles · {} sommets · {n} morceau{} · {}", bilan.triangles, bilan.sommets, if n > 1 { "x" } else { "" }, dimensions(&bilan)));
        let defauts = bilan.defauts();
        if bilan.ferme() {
            cx.note(&mut b, &format!("Volume fermé : {} cm³.", fr((bilan.volume / 100.0).round() / 10.0)));
        } else {
            cx.note(&mut b, &format!("À reprendre : {}.", defauts.join(", ")));
        }
        if cx.liens(&mut b, lien(10), &["Tout nettoyer"]).is_some() {
            geste = Some(GesteMaillage::Nettoyer(Nettoyage::Tout));
        }
        let diag = bilan.boite.map_or(1.0, |(lo, hi)| ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt());
        let tol = (diag * 1e-6).max(1e-6);
        match cx.liens(&mut b, lien(11), &["Souder", "Dégénérés", "Replis", "Îlots"]) {
            Some(0) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Souder(tol))),
            Some(1) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Degeneres)),
            Some(2) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Replis)),
            Some(_) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Ilots(maille::PART_ILOT))),
            None => {}
        }
        let petits = format!("Trous ≤ {}", maille::PETIT_TROU);
        match cx.liens(&mut b, lien(12), &[petits.as_str(), "Orienter"]) {
            Some(0) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Trous(maille::PETIT_TROU))),
            Some(_) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Orienter)),
            None => {}
        }
        if bilan.ferme() {
            if cx.liens(&mut b, lien(13), &["Nouvelle brique"]).is_some() {
                geste = Some(GesteMaillage::Brique);
            }
        } else {
            cx.note(&mut b, "Une brique se fait d'un volume fermé : les grandes ouvertures se fermeront à la 5.20.");
        }
        cx.note(&mut b, "Souder : sommets confondus. Dégénérés : triangles sans aire ou en double. Replis : sur une arête à 3 faces ou plus, ne garder que les deux qui se prolongent. Îlots : morceaux de moins de 2 % du plus gros. Orienter : les faces vers l'extérieur.");
        cx.body_end(b, &mut self.scrolls);
        if let Some(g) = geste {
            self.active = f;
            match self.geste_maillage(f, g) {
                Ok(x) => self.avis_maillages = (!x.is_empty()).then_some(x),
                Err(x) => self.avis_maillages = Some(x),
            }
        }
    }

    /// La section Maillages du panneau Profils, réseaux et maillages : la
    /// bibliothèque, le nom du choisi, Copier et Supprimer, et l'import.
    pub(super) fn section_maillages(&mut self, cx: &mut Cx, b: &mut Body, nouvelle: &mut Option<Saisie>) {
        let plie = self.bib_plis[2];
        let (bascule, deplier) = cx.section_repliable(b, sub_id(PANNEAU_MAILLAGES, 1), "MAILLAGES", !plie, Some(if self.maille_import && !plie { "Fermer l'import" } else { "Importer" }));
        if bascule {
            self.bib_plis[2] = !plie;
        }
        if let Some(x) = &self.avis_maillages {
            cx.note(b, x);
        }
        let mut geste: Option<GesteMaillage> = None;
        if deplier {
            // Replié, Importer déplie la section et ouvre l'import
            if plie {
                self.bib_plis[2] = false;
                if !self.maille_import {
                    geste = Some(GesteMaillage::DeplierImport);
                }
            } else {
                geste = Some(GesteMaillage::DeplierImport);
            }
        }
        if plie {
            if let Some(g) = geste {
                if let Err(x) = self.geste_maillage(self.active, g) {
                    self.avis_maillages = Some(x);
                }
            }
            return;
        }
        if self.maille_import {
            geste = self.rubrique_import_maille(cx, b, sub_id(PANNEAU_MAILLAGES, 2_000)).or(geste);
        }
        let liste = self.bibliotheque_maillages();
        let resumes: Vec<String> = liste.iter().map(|x| self.resume_de(x)).collect();
        if liste.is_empty() {
            cx.note(b, "Aucun maillage dans Briques/maillages.");
        }
        let mut choix: Option<Option<String>> = None;
        // 0 : copier, 1 : demander la corbeille, 2 : confirmer, 3 : renoncer
        let mut action: Option<usize> = None;
        let choisi = self.maille_copie.as_ref().map(|c| (c.maille.id.clone(), c.maille.nom.clone(), c.modifie, resume_bilan(&c.bilan)));
        let lignes: Vec<(String, String, bool)> = liste
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let est = choisi.as_ref().is_some_and(|c| c.0 == x.id);
                match choisi.as_ref().filter(|_| est) {
                    Some(c) => (c.1.clone(), if c.2 { format!("modifié · {}", c.3) } else { c.3.clone() }, true),
                    None => (x.nom.clone(), resumes[i].clone(), false),
                }
            })
            .collect();
        let (saisie, clavier, jeter) = (&mut self.saisie, &mut self.clavier, self.jeter_maille);
        let touche = profils::liste_en_colonnes(cx, b, sub_id(PANNEAU_MAILLAGES, 100), &lignes, |cx, b, i| {
            let x = &liste[i];
            rangee_champs(cx, b, saisie, clavier, nouvelle, |k| sub_id(CHAMPS_MAILLAGE, 1_000_000 + k), "nom", vec![(Champ::NomMaille, lignes[i].0.clone())], 0, &x.id);
            cx.note(b, &format!("Briques/maillages/{}.{} · de {}", x.id, maille::EXT, if x.source.is_empty() { "?" } else { &x.source }));
            if jeter {
                cx.note(b, "Mettre ce maillage à la corbeille ? Les briques gardent leur copie.");
                match cx.liens(b, sub_id(PANNEAU_MAILLAGES, 4), &["Confirmer la suppression", "Fermer"]) {
                    Some(0) => action = Some(2),
                    Some(_) => action = Some(3),
                    None => {}
                }
            } else {
                match cx.liens(b, sub_id(PANNEAU_MAILLAGES, 5), &["Copier", "Supprimer le maillage"]) {
                    Some(0) => action = Some(0),
                    Some(_) => action = Some(1),
                    None => {}
                }
            }
        });
        if let Some(i) = touche {
            choix = Some(if lignes[i].2 { None } else { Some(liste[i].id.clone()) });
        }
        let r = if let Some(g) = geste {
            self.geste_maillage(self.active, g)
        } else if let Some(c) = choix {
            self.choisir_maille(c).map(|_| String::new())
        } else {
            match action {
                Some(0) => self.copier_maille().map(|_| String::new()),
                Some(1) => {
                    self.jeter_maille = true;
                    Ok(String::new())
                }
                Some(2) => self.supprimer_maille(),
                Some(_) => {
                    self.jeter_maille = false;
                    Ok(String::new())
                }
                None => return,
            }
        };
        match r {
            Ok(m) => self.avis_maillages = (!m.is_empty()).then_some(m),
            Err(x) => self.avis_maillages = Some(x),
        }
    }

    /// L'état du maillage choisi, pour le pilote.
    fn etat_maille(&self) -> String {
        let Some(c) = &self.maille_copie else { return "aucun maillage choisi".into() };
        let (m, b) = (&c.maille, &c.bilan);
        let mut l = vec![format!("{} « {} »{} : {}", m.id, m.nom, if c.modifie { " (modifié)" } else { "" }, resume_bilan(b))];
        l.push(format!("  {} triangles, {} sommets, {} morceau(x), {}", b.triangles, b.sommets, b.composantes, dimensions(b)));
        l.push(format!("  bords {} ({} trous), 3 faces et plus {}, retournées {}, dégénérés {}, doublons {}, à souder {}, inutilisés {}", b.bords, b.trous, b.replis, b.retournees, b.degeneres, b.doublons, b.confondus, b.inutilises));
        l.push(format!("  volume {} mm³{}", fr(b.volume.round()), if b.ferme() { ", fermé" } else { "" }));
        l.push(format!("  unité d'import : {}", maille::UNITES[self.maille_unite.min(maille::UNITES.len() - 1)].0));
        l.join("\n")
    }

    /// Les commandes du pilote des maillages.
    pub(super) fn piloter_maillages(&mut self, m: &[String]) -> Result<String, String> {
        let reste = m.get(1..).map(|x| x.join(" ")).unwrap_or_default();
        match m[0].as_str() {
            "maillages" => Ok(self
                .bibliotheque_maillages()
                .iter()
                .map(|x| {
                    let choisi = if self.maille_copie.as_ref().is_some_and(|c| c.maille.id == x.id) { " (choisi)" } else { "" };
                    format!("{} « {} » : {}{choisi}", x.id, x.nom, resume(x))
                })
                .collect::<Vec<_>>()
                .join("\n")),
            "maillage" => {
                if reste.is_empty() {
                    return Ok(self.etat_maille());
                }
                let id = if reste == "aucun" {
                    None
                } else {
                    Some(self.bibliotheque_maillages().iter().find(|x| x.id == reste || x.nom.eq_ignore_ascii_case(&reste)).map(|x| x.id.clone()).ok_or(format!("maillage inconnu : {reste}"))?)
                };
                self.choisir_maille(id)?;
                Ok(self.etat_maille())
            }
            "maillage-importer" => {
                let aide = "maillage-importer <fichier.obj> [mm|cm|m|briques]";
                let mut mots: Vec<String> = m[1..].to_vec();
                if let Some(u) = mots.last().and_then(|u| ["mm", "cm", "m", "briques"].iter().position(|x| *x == u.as_str())) {
                    self.maille_unite = u;
                    mots.pop();
                }
                let fichier = mots.join(" ");
                if fichier.is_empty() {
                    return Err(aide.into());
                }
                self.importer_maille(&fichier).map(|x| format!("{x}\n{}", self.etat_maille()))
            }
            "maillage-nom" => {
                let id = self.maille_copie.as_ref().map(|c| c.maille.id.clone()).ok_or("aucun maillage choisi")?;
                self.modifier_maille(&id, &reste)?;
                Ok(self.etat_maille())
            }
            "maillage-nettoyer" => {
                let aide = "maillage-nettoyer <tout | souder [mm] | degeneres | replis | ilots [%] | trous [n] | orienter>";
                let nombre = |i: usize| m.get(i).map(|x| lire_nombre(x)).transpose();
                let n = match m.get(1).map(|x| x.as_str()) {
                    Some("tout") => Nettoyage::Tout,
                    Some("souder") => Nettoyage::Souder(nombre(2)?.unwrap_or_else(|| self.maille_copie.as_ref().map_or(1e-6, |c| (c.maille.diagonale() * 1e-6).max(1e-6)))),
                    Some("degeneres") => Nettoyage::Degeneres,
                    Some("replis") => Nettoyage::Replis,
                    Some("ilots") => Nettoyage::Ilots(nombre(2)?.map_or(maille::PART_ILOT, |p| p / 100.0)),
                    Some("trous") => Nettoyage::Trous(nombre(2)?.map_or(maille::PETIT_TROU, |n| n.max(3.0) as usize)),
                    Some("orienter") => Nettoyage::Orienter,
                    _ => return Err(aide.into()),
                };
                let fait = self.nettoyer_maille(n)?;
                Ok(format!("{fait}\n{}", self.etat_maille()))
            }
            "maillage-enregistrer" => self.enregistrer_maille(),
            "maillage-abandonner" => self.abandonner_maille().map(|x| format!("{x}\n{}", self.etat_maille())),
            "maillage-copier" => self.copier_maille().map(|id| format!("{id} créé et choisi")),
            "maillage-corbeille" => self.supprimer_maille(),
            "maillage-brique" => self.brique_de_maille(),
            _ => Err(format!("commande inconnue : {}", m[0])),
        }
    }
}
