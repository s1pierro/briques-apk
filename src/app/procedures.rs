//! Les modes Procédures et Aperçu : la liste des procédures du disque, les
//! paramètres d'essai de la choisie, son diagnostic et son script ; sa pièce en 3D,
//! calculée en fond (voir `crate::procedure`).

use super::*;
use crate::procedure::{self, Genre, Procedure};
use std::sync::atomic::{AtomicBool, Ordering};

const PROCEDURES: Id = id("procedures");
const CHAMPS_PROCEDURE: Id = id("champs-procedure");

/// La pièce d'une procédure calculée pour l'aperçu : son maillage, ses
/// triangles, son volume et sa boîte, ou pourquoi elle manque.
pub(super) struct Apercu {
    pub cle: String,
    pub id: String,
    pub resultat: Result<(Arc<Maillage>, usize, f64, [f32; 3]), String>,
    pub duree: f32,
    /// L'échelle du calcul : 1 mm du script en unités.
    pub echelle: f64,
}

/// Une valeur en clair, à la française.
fn clair(x: f64) -> String {
    let s = format!("{:.4}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

/// Un volume en unités³, à trois chiffres significatifs, et en mm³ (`k` : 1 mm en
/// unités).
fn volume_clair(v: f64, k: f64) -> String {
    let significatif = |x: f64| -> String {
        if x == 0.0 || !x.is_finite() {
            return "0".into();
        }
        let d = (2.0 - x.abs().log10().floor()).max(0.0) as usize;
        let s = format!("{:.*}", d, x);
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        s.replace('.', ",")
    };
    format!("{} ({} mm³)", significatif(v), significatif(v / (k * k * k)))
}

/// L'empreinte d'un texte (FNV-1a), pour reconnaître un script modifié.
fn empreinte(t: &str) -> u64 {
    t.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

impl App {
    pub(super) fn procedure(&self, id: &str) -> Option<&Procedure> {
        self.catalogue.as_ref().and_then(|c| c.procedures.iter().find(|p| p.id == id))
    }

    /// L'échelle d'essai de la procédure `p` : choisie, sinon celle de son en-tête.
    fn echelle_essai(&self, p: &Procedure) -> f64 {
        self.essais.get(&p.id).and_then(|e| e.get("echelle")).and_then(|x| x.parse().ok()).unwrap_or(p.echelle)
    }

    /// Donne au paramètre `nom` de la procédure `id` une valeur d'essai.
    pub(super) fn valeur_procedure(&mut self, id: &str, nom: &str, texte: &str) -> Result<(), String> {
        let p = self.procedure(id).ok_or(format!("procédure inconnue : {id}"))?;
        let x = p.parametres.iter().find(|x| x.nom == nom).ok_or(format!("{} n'a pas de paramètre {nom}", p.nom))?;
        let v = procedure::verifier(x, texte)?;
        self.essais.entry(id.to_string()).or_default().insert(nom.to_string(), v);
        Ok(())
    }

    /// Ce que l'aperçu doit montrer, s'il y a une cellule Procédures ou Aperçu et
    /// une procédure choisie : sa clé, la procédure, ses valeurs, son échelle.
    fn apercu_voulu(&self) -> Option<(String, Procedure, HashMap<String, String>, f64, Vec<Arc<crate::profil::Profil>>, Vec<Arc<crate::reseau::Reseau>>)> {
        if !self.cellules.keys().any(|f| matches!(self.mode(*f), MODE_PROCEDURES | MODE_APERCU)) {
            return None;
        }
        let p = self.procedure(self.procedure_choisie.as_deref()?)?.clone();
        let essai = self.essais.get(&p.id).cloned().unwrap_or_default();
        let k = self.echelle_essai(&p);
        let valeurs: Vec<String> = procedure::valeurs(&p, &essai).into_iter().map(|(n, v)| format!("{n}={v}")).collect();
        // Les profils qu'elle reçoit, tels que la bibliothèque les a (copie de
        // travail du mode Profil comprise)
        // Et les réseaux (copie de travail du mode Réseau comprise), avec les
        // profils de leurs sections (6.50)
        let ids = procedure::reseaux_de(&p, &procedure::valeurs(&p, &essai));
        let reseaux: Vec<Arc<crate::reseau::Reseau>> = ids.iter().filter_map(|id| self.reseau_vu(id)).collect();
        let mut ids = procedure::profils_de(&p, &procedure::valeurs(&p, &essai));
        for s in reseaux.iter().flat_map(|r| r.sections.iter()) {
            if !ids.contains(&s.profil) {
                ids.push(s.profil.clone());
            }
        }
        let profils: Vec<Arc<crate::profil::Profil>> = ids.iter().filter_map(|id| self.profil_vu(id)).collect();
        let mut texte_profils: String = profils.iter().map(|x| crate::profil::ecrire(x)).collect();
        texte_profils.extend(reseaux.iter().map(|x| crate::reseau::ecrire(x)));
        let cle = format!("{}|{:x}|{}|{k}|{:x}", p.id, empreinte(&p.texte), valeurs.join(";"), empreinte(&texte_profils));
        Some((cle, p, essai, k, profils, reseaux))
    }

    /// Recueille l'aperçu calculé, et lance celui qui manque (un seul à la fois ;
    /// celui qui n'est plus voulu s'arrête).
    pub(super) fn suivre_apercu(&mut self) {
        if let Some((_, res, _)) = &self.apercu_calcul {
            let fini = res.lock().ok().and_then(|mut x| x.take());
            if let Some(a) = fini {
                self.apercu = Some(a);
                self.apercu_calcul = None;
            }
        }
        let voulu = self.apercu_voulu();
        if let Some((cle, _, arret)) = &self.apercu_calcul {
            if voulu.as_ref().map(|v| &v.0) != Some(cle) {
                arret.store(true, Ordering::Relaxed);
                self.apercu_calcul = None;
            }
        }
        let Some((cle, p, essai, k, profils, reseaux)) = voulu else { return };
        if self.apercu_calcul.is_some() || self.apercu.as_ref().is_some_and(|a| a.cle == cle) {
            return;
        }
        let res = Arc::new(Mutex::new(None));
        let arret = Arc::new(AtomicBool::new(false));
        let (r, a, c) = (res.clone(), arret.clone(), cle.clone());
        let lance = std::thread::Builder::new().stack_size(32 << 20).spawn(move || {
            let t0 = std::time::Instant::now();
            let resultat = procedure::executer(&p, &essai, k, 0, &profils, &reseaux, Some(a)).map(|x| {
                let palette = csg::Palette { teintes: vec![([0.79, 0.80, 0.82], Some(0.7))] };
                let m = csg::maillage(&x.volume, &palette);
                let boite = std::array::from_fn(|i| m.max[i] - m.min[i]);
                (Arc::new(m), x.triangles, procedure::mesure(&x.volume), boite)
            });
            if let Ok(mut x) = r.lock() {
                *x = Some(Apercu { cle: c, id: p.id.clone(), resultat, duree: t0.elapsed().as_secs_f32(), echelle: k });
            }
        });
        match lance {
            Ok(_) => self.apercu_calcul = Some((cle, res, arret)),
            Err(e) => self.apercu = Some(Apercu { cle, id: self.procedure_choisie.clone().unwrap_or_default(), resultat: Err(format!("calcul impossible à lancer : {e}")), duree: 0.0, echelle: k }),
        }
    }

    /// L'aperçu de la procédure choisie, s'il est à jour de ses valeurs.
    fn apercu_a_jour(&self) -> Option<&Apercu> {
        let cle = self.apercu_voulu()?.0;
        self.apercu.as_ref().filter(|a| a.cle == cle)
    }

    /// Ce que montre une cellule Aperçu : la pièce calculée de la procédure
    /// choisie (la dernière, le temps d'en calculer une autre).
    pub(super) fn objets_apercu(&self) -> Vec<(Arc<Maillage>, Mat4, f32)> {
        match &self.apercu {
            Some(Apercu { id, resultat: Ok((m, ..)), .. }) if Some(id) == self.procedure_choisie.as_ref() => vec![(m.clone(), math::scale(1.0), 1.0)],
            _ => Vec::new(),
        }
    }

    /// L'état de l'aperçu, en une ligne.
    fn etat_apercu(&self) -> String {
        let Some(id) = &self.procedure_choisie else { return "Aucune procédure choisie (mode Procédures).".into() };
        let nom = self.procedure(id).map_or(id.clone(), |p| p.nom.clone());
        if self.apercu_calcul.is_some() {
            return format!("{nom} : calcul…");
        }
        match self.apercu_a_jour() {
            None => format!("{nom} : en attente"),
            Some(a) => match &a.resultat {
                Ok((_, t, v, b)) => format!("{nom} : {t} triangles · volume {} · {} × {} × {} · {:.2} s", volume_clair(*v, a.echelle), clair(b[0] as f64), clair(b[1] as f64), clair(b[2] as f64), a.duree),
                Err(e) => format!("{nom} : {e}"),
            },
        }
    }

    /// La légende d'une cellule Aperçu, en bas à gauche, coupée en lignes à la
    /// largeur de la cellule.
    pub(super) fn legende_apercu(&self, cx: &mut Cx, c: Rect) {
        let t = self.etat_apercu();
        let col = cx.couleurs();
        let erreur = self.apercu_a_jour().is_some_and(|a| a.resultat.is_err());
        let (pad, dp) = (cx.pad(), cx.dp);
        let largeur = (c.w - 2.0 * pad).max(40.0 * dp);
        let mut lignes: Vec<String> = Vec::new();
        for mot in t.split(' ') {
            match lignes.last_mut() {
                Some(l) if cx.measure(&format!("{l} {mot}"), 13.0) <= largeur => {
                    l.push(' ');
                    l.push_str(mot);
                }
                _ => lignes.push(mot.to_string()),
            }
        }
        let h = 18.0 * dp;
        let bas = c.bottom() - pad - 8.0 * dp;
        let n = lignes.len();
        for (i, l) in lignes.iter().enumerate() {
            cx.text_at(c.x + pad, bas - (n - 1 - i) as f32 * h, l, 13.0, if erreur { [0xE0, 0x50, 0x40, 255] } else { col.pale });
        }
    }

    /// Le mode Procédures de la cellule `f`.
    pub(super) fn contenu_procedures(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        let mut b = cx.body(sub_id(PROCEDURES, f as usize), r, &self.scrolls);
        let liste = self.catalogue.as_ref().map(|c| c.procedures.clone()).unwrap_or_default();
        let relire = cx.section_lien(&mut b, sub_id(PROCEDURES, 1_000_000 + f as usize), "PROCÉDURES", "Relire");
        if let Some(x) = &self.avis_procedures {
            cx.note(&mut b, x);
        }
        if liste.is_empty() {
            cx.note(&mut b, "Aucune procédure dans Briques/procedures.");
        }
        let lien = |k: usize| sub_id(PROCEDURES, f as usize * 10_000 + k);
        let mut choix: Option<Option<String>> = None;
        let mut nouvelle: Option<Saisie> = None;
        // (paramètre, valeur) d'un lien ; `echelle` pour l'échelle ; vide : les défauts
        let mut valeur: Option<(String, String)> = None;
        let voulu = self.apercu_voulu().map(|v| v.0);
        let profils = self.bibliotheque_profils();
        let reseaux = self.bibliotheque_reseaux();
        for (i, p) in liste.iter().enumerate() {
            let est = self.procedure_choisie.as_deref() == Some(p.id.as_str());
            let n = p.parametres.len();
            let info = if p.refus.is_empty() { format!("{n} paramètre{}", if n > 1 { "s" } else { "" }) } else { format!("en-tête : {} erreur{}", p.refus.len(), if p.refus.len() > 1 { "s" } else { "" }) };
            if cx.ligne_double(&mut b, lien(i), &p.nom, None, &info, est) {
                choix = Some(if est { None } else { Some(p.id.clone()) });
            }
            if !est {
                continue;
            }
            if !p.description.is_empty() {
                cx.note(&mut b, &p.description);
            }
            for (ligne, e) in &p.refus {
                cx.note(&mut b, &format!("Ligne {ligne} : {e}"));
            }
            // Les paramètres d'essai
            let essai = self.essais.get(&p.id).cloned().unwrap_or_default();
            let toutes = procedure::valeurs(p, &essai);
            for (j, (x, (_, v))) in p.parametres.iter().zip(toutes.iter().cloned()).enumerate() {
                if !procedure::actif(x, &toutes) {
                    continue;
                }
                match &x.genre {
                    Genre::Choix(l) => {
                        cx.note(&mut b, &if x.aide.is_empty() { format!("{} :", x.nom) } else { format!("{} ({}) :", x.nom, x.aide) });
                        let t: Vec<String> = l.iter().map(|c| if *c == v { format!("[{c}]") } else { c.clone() }).collect();
                        if let Some(k) = cx.choix(&mut b, lien(1000 + j), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                            valeur = Some((x.nom.clone(), l[k].clone()));
                        }
                    }
                    Genre::Reseau => {
                        cx.note(&mut b, &if x.aide.is_empty() { format!("{} (réseau) :", x.nom) } else { format!("{} ({}) :", x.nom, x.aide) });
                        if !reseaux.iter().any(|q| q.id == v) {
                            cx.note(&mut b, &format!("Réseau {v} absent de la bibliothèque."));
                        }
                        let t: Vec<String> = reseaux.iter().map(|q| if q.id == v { format!("[{}]", q.nom) } else { q.nom.clone() }).collect();
                        if let Some(k) = cx.choix(&mut b, lien(1000 + j), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                            valeur = Some((x.nom.clone(), reseaux[k].id.clone()));
                        }
                    }
                    Genre::Profil => {
                        cx.note(&mut b, &if x.aide.is_empty() { format!("{} (profil) :", x.nom) } else { format!("{} ({}) :", x.nom, x.aide) });
                        if !profils.iter().any(|q| q.id == v) {
                            cx.note(&mut b, &format!("Profil {v} absent de la bibliothèque."));
                        }
                        let t: Vec<String> = profils.iter().map(|q| if q.id == v { format!("[{}]", q.nom) } else { q.nom.clone() }).collect();
                        if let Some(k) = cx.choix(&mut b, lien(1000 + j), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                            valeur = Some((x.nom.clone(), profils[k].id.clone()));
                        }
                    }
                    _ => {
                        rangee_champs(cx, &mut b, &mut self.saisie, &mut self.clavier, &mut nouvelle, |k| sub_id(CHAMPS_PROCEDURE, (f as usize * 100 + j) * 4 + k), &x.nom, vec![(Champ::Procedure(j), v.replace('.', ","))], 0, &p.id);
                        if !x.aide.is_empty() {
                            cx.note(&mut b, &x.aide);
                        }
                    }
                }
            }
            // L'échelle, en base 10
            let k = self.echelle_essai(p);
            cx.note(&mut b, &format!("Échelle : 1 mm du script = {} unité", clair(k)));
            let t: Vec<String> = procedure::ECHELLES.iter().map(|e| if (e - k).abs() < 1e-12 { format!("[×{}]", clair(*e)) } else { format!("×{}", clair(*e)) }).collect();
            if let Some(i) = cx.choix(&mut b, lien(2000), &t.iter().map(|x| x.as_str()).collect::<Vec<_>>()) {
                valeur = Some(("echelle".into(), format!("{}", procedure::ECHELLES[i])));
            }
            if !essai.is_empty() && cx.liens(&mut b, lien(2001), &["Valeurs par défaut"]).is_some() {
                valeur = Some((String::new(), String::new()));
            }
            // Le diagnostic
            cx.section(&mut b, "DIAGNOSTIC");
            let a = self.apercu.as_ref().filter(|a| Some(&a.cle) == voulu.as_ref());
            cx.note(
                &mut b,
                &match (a, self.apercu_calcul.is_some()) {
                    (_, true) => "Calcul en cours…".to_string(),
                    (None, false) => "En attente du calcul.".to_string(),
                    (Some(a), _) => match &a.resultat {
                        Ok((_, t, v, bx)) => format!("Rien à signaler : {t} triangles, volume {}, boîte {} × {} × {}, calculée en {:.2} s.", volume_clair(*v, a.echelle), clair(bx[0] as f64), clair(bx[1] as f64), clair(bx[2] as f64), a.duree),
                        Err(e) => format!("Impossible : {e}"),
                    },
                },
            );
            // Le script, en chasse fixe, ses lignes numérotées et coupées à la largeur
            cx.section(&mut b, "SCRIPT");
            cx.note(&mut b, &format!("Briques/procedures/{}.{}", p.id, procedure::EXT));
            let (dp, col) = (cx.dp, cx.couleurs());
            let taille = 12.0;
            let h = (17.0 * dp).round();
            let large = cx.mesure_mono("0", taille).max(1.0);
            let place = (((b.w - 8.0 * dp) / large).floor() as usize).max(12);
            for (n, l) in p.texte.lines().enumerate() {
                let commentaire = l.trim_start().starts_with("//");
                let couleur = if commentaire { col.pale } else { col.texte };
                let chars: Vec<char> = l.chars().collect();
                let mut debut = 0;
                let mut premiere = true;
                loop {
                    let marge = if premiere { format!("{:>3} ", n + 1) } else { "    ".to_string() };
                    let reste = place.saturating_sub(4).max(8);
                    let fin = (debut + reste).min(chars.len());
                    let morceau: String = chars[debut..fin].iter().collect();
                    cx.mono_at(b.x + 4.0 * dp, b.y + h / 2.0, &marge, taille, col.pale);
                    cx.mono_at(b.x + 4.0 * dp + 4.0 * large, b.y + h / 2.0, &morceau, taille, couleur);
                    b.y += h;
                    debut = fin;
                    premiere = false;
                    if debut >= chars.len() {
                        break;
                    }
                }
            }
            b.y += 8.0 * dp;
        }
        cx.body_end(b, &mut self.scrolls);
        if relire {
            self.relire();
            let n = self.catalogue.as_ref().map_or(0, |c| c.procedures.len());
            self.avis_procedures = Some(format!("{n} procédure{} relue{}.", if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }));
        }
        if let Some(c) = choix {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.active = f;
            self.procedure_choisie = c;
            self.avis_procedures = None;
        }
        if let (Some((nom, v)), Some(id)) = (valeur, self.procedure_choisie.clone()) {
            self.avis_procedures = None;
            if nom.is_empty() {
                self.essais.remove(&id);
            } else if nom == "echelle" {
                self.essais.entry(id).or_default().insert(nom, v);
            } else if let Err(x) = self.valeur_procedure(&id, &nom, &v) {
                self.avis_procedures = Some(x);
            }
        }
        // Un autre champ prend le focus : le précédent est validé d'abord
        if let Some(n) = nouvelle {
            if !self.valider_saisie() {
                self.saisie = None;
            }
            self.avis_procedures = None;
            self.saisie = Some(n);
        }
    }

    /// Les commandes du pilote des procédures.
    pub(super) fn piloter_procedures(&mut self, m: &[String]) -> Result<String, String> {
        let reste = m.get(1..).map(|x| x.join(" ")).unwrap_or_default();
        match m[0].as_str() {
            "procedures" => {
                if reste == "relire" {
                    self.relire();
                }
                let l = self.catalogue.as_ref().map(|c| c.procedures.clone()).unwrap_or_default();
                Ok(l.iter()
                    .map(|p| {
                        let choisie = if self.procedure_choisie.as_deref() == Some(p.id.as_str()) { " (choisie)" } else { "" };
                        let refus: String = p.refus.iter().map(|(n, e)| format!("\n  ligne {n} : {e}")).collect();
                        format!("{} « {} » : {}{choisie}{refus}", p.id, p.nom, p.parametres.iter().map(|x| x.nom.as_str()).collect::<Vec<_>>().join(", "))
                    })
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
            "procedure" => {
                if reste == "aucune" || reste.is_empty() {
                    self.procedure_choisie = None;
                    return Ok("aucune procédure choisie".into());
                }
                let p = self.catalogue.as_ref().and_then(|c| c.procedures.iter().find(|p| p.id == reste || p.nom.eq_ignore_ascii_case(&reste))).ok_or(format!("procédure inconnue : {reste}"))?;
                let (id, nom) = (p.id.clone(), p.nom.clone());
                self.procedure_choisie = Some(id.clone());
                Ok(format!("{id} « {nom} » choisie"))
            }
            "procedure-valeur" => {
                let id = self.procedure_choisie.clone().ok_or("aucune procédure choisie")?;
                let nom = m.get(1).ok_or("procedure-valeur <paramètre> <valeur>")?.clone();
                self.valeur_procedure(&id, &nom, &m.get(2..).map(|x| x.join(" ")).unwrap_or_default())?;
                let p = self.procedure(&id).ok_or("procédure perdue")?;
                let e = self.essais.get(&id).cloned().unwrap_or_default();
                Ok(procedure::valeurs(p, &e).into_iter().map(|(n, v)| format!("{n} = {v}")).collect::<Vec<_>>().join(", "))
            }
            "procedure-echelle" => {
                let id = self.procedure_choisie.clone().ok_or("aucune procédure choisie")?;
                let k: f64 = reste.replace(',', ".").parse().ok().filter(|x: &f64| *x > 0.0 && x.is_finite()).ok_or("procedure-echelle <k>, positif")?;
                self.essais.entry(id).or_default().insert("echelle".into(), format!("{k}"));
                Ok(format!("échelle {k}"))
            }
            "procedure-defauts" => {
                let id = self.procedure_choisie.clone().ok_or("aucune procédure choisie")?;
                self.essais.remove(&id);
                Ok("valeurs par défaut".into())
            }
            _ => Ok(self.etat_apercu()),
        }
    }
}
