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
use crate::maille::{self, Bilan, Maille, Symetrie, AXES};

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
    /// Le plan de symétrie (5.20) : son dessin, ses écarts (médian, 95 %, mm),
    /// les défauts du bord de chaque côté.
    pub plan: Option<Arc<crate::csg::Maillage>>,
    pub ecarts: Option<(f64, f64)>,
    pub cotes: Option<(usize, usize)>,
}

impl CopieMaille {
    pub fn new(maille: Maille, modifie: bool) -> CopieMaille {
        let bilan = maille.bilan();
        let affichage = Arc::new(maille::affichage(&maille));
        let plan = maille.symetrie.and_then(|s| maille::affichage_plan(&maille, s, affichage.decalage)).map(Arc::new);
        let ecarts = maille.symetrie.map(|s| maille.ecart_symetrie(s));
        let cotes = maille.symetrie.map(|s| maille.defauts_par_cote(s));
        CopieMaille { maille, modifie, bilan, affichage, plan, ecarts, cotes }
    }
}

/// Le nom d'un côté du plan : « z < 69,6 » ou « z > 69,6 ».
fn cote_plan(s: Symetrie, plus: bool) -> String {
    format!("{} {} {}", AXES[s.axe], if plus { ">" } else { "<" }, fr(s.position))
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
    /// Le bord (5.20) : araser les dents, combler les encoches plus fermées
    /// que cet angle (degrés), lisser (pas, passes).
    Dents,
    Encoches(f64),
    Lisser(f64, usize),
    /// Simplifier par fusion d'arêtes, à cette tolérance (mm, 5.80).
    Simplifier(f64),
    /// Fermer la plus grande ouverture (5.30).
    Fermer,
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
    /// La symétrie (5.20) : chercher le plan, en poser un (ou aucun), garder
    /// le côté + (vrai) ou − et le refléter.
    ChercherPlan,
    Plan(Option<Symetrie>),
    Symetriser(bool),
    /// L'export du maillage choisi en OBJ (5.80).
    Exporter,
    /// L'origine de la brique à venir (5.50).
    Origine(crate::import::Origine),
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
            Nettoyage::Dents => {
                let k = m.araser_dents();
                vec![format!("{k} dent{} arasée{}", s(k), s(k))]
            }
            Nettoyage::Encoches(a) => {
                let k = m.combler_encoches(a);
                vec![format!("{k} encoche{} comblée{}", s(k), s(k))]
            }
            Nettoyage::Fermer => {
                let (b, t, k) = m.fermer_ouverture()?;
                vec![format!("ouverture de {b} arêtes fermée : {t} triangles et {k} sommet{} ajoutés", s(k))]
            }
            Nettoyage::Simplifier(tol) => {
                let avant = m.triangles.len();
                let k = m.simplifier(tol);
                vec![format!("{k} triangle{} retiré{} : {avant} → {} (écart au plus {} mm)", s(k), s(k), m.triangles.len(), fr(tol))]
            }
            Nettoyage::Lisser(pas, passes) => {
                let k = m.lisser_bord(pas, passes);
                vec![format!("bord lissé ({k} sommet{} déplacé{})", s(k), s(k))]
            }
        };
        let change = m != c.maille;
        if change {
            self.maille_copie = Some(CopieMaille::new(m, true));
        }
        Ok(if fait.is_empty() || !change { "Rien à faire.".into() } else { format!("{}.", fait.join(" ; ")) })
    }

    /// Écrit le maillage choisi, tel qu'il est (modifications comprises), en OBJ
    /// dans Briques/import (5.80), sans écraser un fichier déjà là.
    fn exporter_maille(&mut self) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        let racine = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let d = crate::import::dossier(&racine);
        std::fs::create_dir_all(&d).map_err(|e| format!("dossier {} ({e})", d.display()))?;
        // Les mots du nom joints par un tiret, sans tirets doublés (5.80.1)
        let base = c.maille.nom.split(|x: char| !(x.is_alphanumeric() || x == '_')).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
        let base = if base.is_empty() { c.maille.id.clone() } else { format!("{base}-briques") };
        let mut nom = format!("{base}.obj");
        let mut k = 2;
        while d.join(&nom).exists() {
            nom = format!("{base}-{k}.obj");
            k += 1;
        }
        std::fs::write(d.join(&nom), maille::vers_obj(&c.maille)).map_err(|e| format!("écriture de {nom} impossible ({e})"))?;
        Ok(format!("Exporté : Briques/import/{nom} ({} triangles, en mm).", c.maille.triangles.len()))
    }

    /// Cherche le plan de symétrie du maillage choisi et le pose.
    fn chercher_plan_maille(&mut self) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        let (s, med, p95) = c.maille.chercher_symetrie().ok_or("maillage vide")?;
        self.poser_plan_maille(Some(s))?;
        Ok(format!("Plan {} = {} mm : écart médian {} mm, 95 % {} mm.", AXES[s.axe], fr(s.position), fr((med * 10.0).round() / 10.0), fr((p95 * 10.0).round() / 10.0)))
    }

    /// Pose le plan de symétrie du maillage choisi (aucun : le retire).
    fn poser_plan_maille(&mut self, s: Option<Symetrie>) -> Result<(), String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        if c.maille.symetrie == s {
            return Ok(());
        }
        let mut m = c.maille.clone();
        m.symetrie = s;
        self.maille_copie = Some(CopieMaille::new(m, true));
        Ok(())
    }

    /// Garde le côté + (ou −) du plan et le reflète.
    fn symetriser_maille(&mut self, plus: bool) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        let s = c.maille.symetrie.ok_or("aucun plan de symétrie : Chercher le plan d'abord")?;
        let mut m = c.maille.clone();
        let n = m.symetriser(s, plus)?;
        self.maille_copie = Some(CopieMaille::new(m, true));
        Ok(format!("Côté {} gardé et reflété : {n} triangles.", cote_plan(s, plus)))
    }

    /// Une brique neuve faite du maillage choisi : un volume s'il est fermé, sinon
    /// une surface ouverte (5.40).
    fn brique_de_maille(&mut self) -> Result<String, String> {
        let c = self.maille_copie.as_ref().ok_or("aucun maillage choisi")?;
        let nom = c.maille.nom.clone();
        let m = c.maille.vers_brique()?;
        // Placée par le « déplacer » de son étape (5.50) : le maillage reste
        // celui de la bibliothèque, et tourne autour de la nouvelle origine
        let d = maille::decalage(c.maille.boite(), c.maille.symetrie, self.maille_origine);
        let mut graine = self.graine;
        let mut arbre = Arbre { racine: String::new(), etapes: Vec::new(), maillages: Vec::new(), procedures: Vec::new(), profils: Vec::new(), reseaux: Vec::new() };
        let eid = structure::ajouter_maillage(&mut arbre, m, &nom, &mut graine)?;
        if let Some(e) = arbre.etapes.iter_mut().find(|e| e.id == eid) {
            e.translation = d.map(|x| (x * 0.01 * 1e6).round() / 1e6);
        }
        self.graine = graine;
        let r = self.creer_brique(&nom, arbre)?;
        Ok(format!("{} ; origine {} : déplacée de {} mm", r.trim_end_matches('.'), self.maille_origine.nom(), d.map(|x| fr((x * 10.0).round() / 10.0)).join(" · ")))
    }

    /// Le nom du maillage choisi, ou la position de son plan de symétrie (l'étape
    /// de la saisie : son id).
    pub(super) fn modifier_maille(&mut self, id: &str, champ: &Champ, texte: &str) -> Result<(), String> {
        let c = self.maille_copie.as_mut().filter(|c| c.maille.id == id).ok_or("ce maillage n'est plus choisi")?;
        if *champ == Champ::PlanMaille {
            let x = lire_nombre(texte)?;
            let s = c.maille.symetrie.ok_or("aucun plan de symétrie")?;
            return self.poser_plan_maille(Some(Symetrie { axe: s.axe, position: x }));
        }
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
        let Some(c) = self.maille_copie.as_ref() else { return Vec::new() };
        let mut o = vec![(c.affichage.clone(), math::scale(1.0), 1.0)];
        if let Some(p) = &c.plan {
            o.push((p.clone(), math::scale(1.0), 0.3));
        }
        o
    }

    /// Dans la scène du mode Maillage (5.60) : l'origine de la future brique
    /// (selon l'origine choisie et le plan de symétrie), puis celle du fichier.
    pub(super) fn origines_maillage(&self) -> Option<([f32; 3], [f32; 3])> {
        let c = self.maille_copie.as_ref()?;
        let d = c.affichage.decalage;
        let t = maille::decalage(c.bilan.boite, c.maille.symetrie, self.maille_origine);
        Some((std::array::from_fn(|i| (-t[i] * 0.01) as f32 - d[i]), std::array::from_fn(|i| -d[i])))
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
            GesteMaillage::Origine(o) => {
                self.maille_origine = o;
                Ok(String::new())
            }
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
            GesteMaillage::ChercherPlan => self.chercher_plan_maille(),
            GesteMaillage::Plan(s) => self.poser_plan_maille(s).map(|_| String::new()),
            GesteMaillage::Symetriser(plus) => self.symetriser_maille(plus),
            GesteMaillage::Exporter => self.exporter_maille(),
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
        let _ = copie;
        // Les axes à l'origine de la future brique, le repère d'orientation (5.60)
        if zone.h > 3.0 * cx.commande() && zone.w > 3.0 * cx.commande() {
            self.dessiner_axes(cx, f, zone);
        }
        let Some(copie) = self.maille_copie.as_ref() else { return };
        let (nom, bilan, modifie) = (copie.maille.nom.clone(), copie.bilan.clone(), copie.modifie);
        let (id_maille, symetrie, ecarts, cotes) = (copie.maille.id.clone(), copie.maille.symetrie, copie.ecarts, copie.cotes);
        let boite = bilan.boite;
        let mut nouvelle: Option<Saisie> = None;
        // La légende des teintes, en bas à gauche de la vue
        let (h, marge) = ((cx.commande() * 0.8).round(), cx.ecart());
        if zone.h > 3.0 * h {
            // À droite du repère d'orientation (5.60)
            let mut x = zone.x + 2.0 * marge + 64.0 * dp;
            let y = zone.bottom() - marge - 8.0 * dp;
            for (t, teinte) in [("bord", maille::TEINTES[2]), ("à reprendre", maille::TEINTES[5]), ("dent", maille::TEINTES[4]), ("3 faces et plus", maille::TEINTES[3]), ("dessous", maille::TEINTES[1])] {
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
        // La simplification (5.80)
        cx.section(&mut b, "SIMPLIFIER");
        cx.note(&mut b, &format!("{} triangles : fusionner les arêtes tant que la surface ne s'écarte pas de plus de :", bilan.triangles));
        let tols: Vec<String> = maille::TOLERANCES.iter().map(|t| format!("{} mm", fr(*t))).collect();
        if let Some(k) = cx.liens(&mut b, lien(15), &tols.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
            geste = Some(GesteMaillage::Nettoyer(Nettoyage::Simplifier(maille::TOLERANCES[k])));
        }
        // L'export (5.80)
        if cx.liens(&mut b, lien(16), &["Exporter en OBJ"]).is_some() {
            geste = Some(GesteMaillage::Exporter);
        }
        // Le bord (5.20)
        if bilan.bords > 0 {
            cx.section(&mut b, "BORD");
            let d = bilan.defauts_bord();
            cx.note(&mut b, &format!("{} arêtes de bord · {}", bilan.bords, if d.is_empty() { "propre".to_string() } else { d.join(" · ") }));
            match cx.liens(&mut b, lien(20), &["Araser les dents", "Combler les encoches", "Lisser"]) {
                Some(0) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Dents)),
                Some(1) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Encoches(maille::ENCOCHE))),
                Some(_) => geste = Some(GesteMaillage::Nettoyer(Nettoyage::Lisser(maille::PAS_LISSAGE, 1))),
                None => {}
            }
            // La fermeture (5.30), une fois le bord propre de préférence
            let n = bilan.trous;
            cx.note(&mut b, &format!("{n} ouverture{} : la plus grande se ferme par un fond tendu sur son bord.", if n > 1 { "s" } else { "" }));
            if cx.liens(&mut b, lien(21), &["Fermer l'ouverture"]).is_some() {
                geste = Some(GesteMaillage::Nettoyer(Nettoyage::Fermer));
            }
        }
        // La symétrie (5.20)
        cx.section(&mut b, "SYMÉTRIE");
        match symetrie {
            None => {
                if cx.liens(&mut b, lien(30), &["Chercher le plan"]).is_some() {
                    geste = Some(GesteMaillage::ChercherPlan);
                }
            }
            Some(s) => {
                let axes: Vec<String> = AXES.iter().enumerate().map(|(k, a)| if k == s.axe { format!("[{a}]") } else { a.to_string() }).collect();
                if let Some(k) = cx.choix(&mut b, lien(31), &axes.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                    if k != s.axe {
                        let milieu = boite.map_or(0.0, |(lo, hi)| ((lo[k] + hi[k]) / 2.0 * 100.0).round() / 100.0);
                        geste = Some(GesteMaillage::Plan(Some(Symetrie { axe: k, position: milieu })));
                    }
                }
                let saisie = (&mut self.saisie, &mut self.clavier);
                rangee_champs(cx, &mut b, saisie.0, saisie.1, &mut nouvelle, |k| sub_id(CHAMPS_MAILLAGE, 2_000_000 + f as usize * 10 + k), &format!("{} (mm)", AXES[s.axe]), vec![(Champ::PlanMaille, fr(s.position))], 0, &id_maille);
                if let Some((med, p95)) = ecarts {
                    cx.note(&mut b, &format!("Écart au reflet : médian {} mm, 95 % {} mm.", fr((med * 10.0).round() / 10.0), fr((p95 * 10.0).round() / 10.0)));
                }
                if let Some((moins, plus)) = cotes {
                    if bilan.bords > 0 {
                        cx.note(&mut b, &format!("Défauts du bord : {} côté {}, {} côté {}.", moins, cote_plan(s, false), plus, cote_plan(s, true)));
                    }
                }
                let (g, d) = (format!("Garder {}", cote_plan(s, false)), format!("Garder {}", cote_plan(s, true)));
                match cx.liens(&mut b, lien(32), &[g.as_str(), d.as_str()]) {
                    Some(0) => geste = Some(GesteMaillage::Symetriser(false)),
                    Some(_) => geste = Some(GesteMaillage::Symetriser(true)),
                    None => {}
                }
                match cx.liens(&mut b, lien(33), &["Chercher de nouveau", "Retirer le plan"]) {
                    Some(0) => geste = Some(GesteMaillage::ChercherPlan),
                    Some(_) => geste = Some(GesteMaillage::Plan(None)),
                    None => {}
                }
            }
        }
        if bilan.ferme() || bilan.bords > 0 || bilan.replis > 0 {
            // L'origine de la brique (5.50)
            cx.section(&mut b, "BRIQUE");
            let o = self.maille_origine;
            let noms: Vec<String> = crate::import::Origine::TOUTES.iter().map(|x| if *x == o { format!("[{}]", x.nom()) } else { x.nom().to_string() }).collect();
            if let Some(k) = cx.choix(&mut b, lien(14), &noms.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                geste = Some(GesteMaillage::Origine(crate::import::Origine::TOUTES[k]));
            }
            let d = maille::decalage(bilan.boite, symetrie, o);
            cx.note(&mut b, &match o {
                crate::import::Origine::TelleQuelle => "Origine : celle du fichier.".to_string(),
                _ => format!("Origine : {}{} ; déplacée de {} mm (le « déplacer » de l'étape : à 0, la place du fichier).", if o == crate::import::Origine::Base { "le bas, centré" } else { "le centre de la boîte" }, if symetrie.is_some() { ", sur le plan de symétrie" } else { "" }, d.map(|x| fr((x * 10.0).round() / 10.0)).join(" · ")),
            });
        }
        if bilan.ferme() {
            if cx.liens(&mut b, lien(13), &["Nouvelle brique"]).is_some() {
                geste = Some(GesteMaillage::Brique);
            }
        } else if bilan.bords > 0 || bilan.replis > 0 {
            if cx.liens(&mut b, lien(13), &["Nouvelle brique ouverte"]).is_some() {
                geste = Some(GesteMaillage::Brique);
            }
            cx.note(&mut b, "Une brique ouverte est une surface : rendue des deux côtés, sans volume ni diagnostic. Unie, elle reste telle quelle ; soustraite ou intersectée, elle disparaît (elle n'est pas un outil). Pour un volume : rendre le bord propre, puis Fermer l'ouverture.");
        } else {
            cx.note(&mut b, "Fermé mais à reprendre : nettoyer avant d'en faire une brique.");
        }
        cx.note(&mut b, "Souder : sommets confondus. Dégénérés : triangles sans aire ou en double. Replis : sur une arête à 3 faces ou plus, ne garder que les deux qui se prolongent. Îlots : morceaux de moins de 2 % du plus gros. Orienter : les faces vers l'extérieur.");
        cx.note(&mut b, "Bord : une dent (jaune) est un triangle à deux arêtes de bord ; en orange, les sommets en zigzag et les encoches (creux de moins de 60°). Lisser rapproche chaque sommet du bord du milieu de ses voisins, sur la surface, à répéter. Symétrie : garder le meilleur côté du plan et le refléter, soudé sur le plan.");
        cx.body_end(b, &mut self.scrolls);
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.active = f;
            self.avis_maillages = None;
            self.saisie = Some(n);
        }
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
        l.push(format!("  bord : dents {}, zigzags {}, encoches {}", b.dents, b.zigzags, b.encoches));
        match m.symetrie {
            None => l.push("  symétrie : aucun plan".into()),
            Some(s) => {
                let e = c.ecarts.map_or(String::new(), |(med, p95)| format!(", écart médian {} mm, 95 % {} mm", fr((med * 100.0).round() / 100.0), fr((p95 * 100.0).round() / 100.0)));
                let d = c.cotes.map_or(String::new(), |(a, z)| format!(", défauts du bord {a} côté {} et {z} côté {}", cote_plan(s, false), cote_plan(s, true)));
                l.push(format!("  symétrie : {} = {} mm{e}{d}", AXES[s.axe], fr(s.position)));
            }
        }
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
                self.modifier_maille(&id, &Champ::NomMaille, &reste)?;
                Ok(self.etat_maille())
            }
            "maillage-nettoyer" => {
                let aide = "maillage-nettoyer <tout | souder [mm] | degeneres | replis | ilots [%] | trous [n] | orienter | dents | encoches [degrés] | lisser [pas] [passes] | fermer>";
                let nombre = |i: usize| m.get(i).map(|x| lire_nombre(x)).transpose();
                let n = match m.get(1).map(|x| x.as_str()) {
                    Some("tout") => Nettoyage::Tout,
                    Some("souder") => Nettoyage::Souder(nombre(2)?.unwrap_or_else(|| self.maille_copie.as_ref().map_or(1e-6, |c| (c.maille.diagonale() * 1e-6).max(1e-6)))),
                    Some("degeneres") => Nettoyage::Degeneres,
                    Some("replis") => Nettoyage::Replis,
                    Some("ilots") => Nettoyage::Ilots(nombre(2)?.map_or(maille::PART_ILOT, |p| p / 100.0)),
                    Some("trous") => Nettoyage::Trous(nombre(2)?.map_or(maille::PETIT_TROU, |n| n.max(3.0) as usize)),
                    Some("orienter") => Nettoyage::Orienter,
                    Some("dents") => Nettoyage::Dents,
                    Some("fermer") => Nettoyage::Fermer,
                    Some("simplifier") => Nettoyage::Simplifier(nombre(2)?.unwrap_or(0.5).max(0.001)),
                    Some("encoches") => Nettoyage::Encoches(nombre(2)?.unwrap_or(maille::ENCOCHE)),
                    Some("lisser") => Nettoyage::Lisser(nombre(2)?.unwrap_or(maille::PAS_LISSAGE).clamp(0.0, 1.0), nombre(3)?.map_or(1, |n| n.clamp(1.0, 100.0) as usize)),
                    _ => return Err(aide.into()),
                };
                let fait = self.nettoyer_maille(n)?;
                Ok(format!("{fait}\n{}", self.etat_maille()))
            }
            "maillage-enregistrer" => self.enregistrer_maille(),
            "maillage-abandonner" => self.abandonner_maille().map(|x| format!("{x}\n{}", self.etat_maille())),
            "maillage-copier" => self.copier_maille().map(|id| format!("{id} créé et choisi")),
            "maillage-exporter" => self.exporter_maille(),
            "maillage-corbeille" => self.supprimer_maille(),
            "maillage-brique" => {
                if let Some(x) = m.get(1) {
                    self.maille_origine = crate::import::Origine::lire(x).ok_or("maillage-brique [telle|centre|base]")?;
                }
                self.brique_de_maille()
            }
            "maillage-symetrie" => {
                let aide = "maillage-symetrie [chercher | aucune | <x|y|z> <mm>]";
                match m.get(1).map(|x| x.as_str()) {
                    None => {}
                    Some("chercher") => {
                        let x = self.chercher_plan_maille()?;
                        return Ok(format!("{x}\n{}", self.etat_maille()));
                    }
                    Some("aucune") => self.poser_plan_maille(None)?,
                    Some(a) => {
                        let axe = AXES.iter().position(|x| *x == a).ok_or(aide)?;
                        let position = lire_nombre(m.get(2).ok_or(aide)?)?;
                        self.poser_plan_maille(Some(Symetrie { axe, position }))?;
                    }
                }
                Ok(self.etat_maille())
            }
            "maillage-symetriser" => {
                let plus = match m.get(1).map(|x| x.as_str()) {
                    Some("moins") => false,
                    Some("plus") => true,
                    _ => return Err("maillage-symetriser <moins|plus> (le côté gardé)".into()),
                };
                let x = self.symetriser_maille(plus)?;
                Ok(format!("{x}\n{}", self.etat_maille()))
            }
            _ => Err(format!("commande inconnue : {}", m[0])),
        }
    }
}
