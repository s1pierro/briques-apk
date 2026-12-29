//! Le panneau Méca : les types de slots et les liaisons, modifiés dans une copie de
//! travail de toute la méca, enregistrée ou abandonnée en bloc. Un type qui sert
//! encore (à une brique, à une liaison) ne se supprime pas.

use super::*;
use crate::modele::{Liaison, Meca, TypeSlot};

/// Les genres de degrés de liberté de rBang, et leur nom en clair.
const GENRES: [(&str, &str); 5] = [("rotation", "rotation"), ("translation", "translation"), ("ball", "rotule"), ("cylindrical", "cylindrique"), ("cardan", "cardan")];

/// Les genres d'un degré de liberté dans l'interrupteur du panneau (4.90), avec
/// leur icône.
const GENRES_ICONES: [(&str, Icon); 5] = [("rotation", Icon::DdlPivot), ("translation", Icon::DdlGlissiere), ("cylindrical", Icon::DdlPivotGlissant), ("ball", Icon::DdlRotule), ("cardan", Icon::DdlCardan)];

/// L'icône d'une liaison (4.90), d'après ses degrés de liberté de simulation :
/// soudée ou sans degré de liberté, une soudure.
fn icone_liaison(l: &Liaison) -> Icon {
    let a = |g: &str| l.ddl.iter().any(|d| d.genre == g);
    if l.genre == "weld" || l.ddl.is_empty() {
        Icon::DdlSoudure
    } else if a("ball") {
        Icon::DdlRotule
    } else if a("cardan") {
        Icon::DdlCardan
    } else if a("cylindrical") || (a("rotation") && a("translation")) {
        Icon::DdlPivotGlissant
    } else if a("translation") {
        Icon::DdlGlissiere
    } else {
        Icon::DdlPivot
    }
}

/// Les modèles d'une nouvelle liaison (4.10), dans l'ordre des liens du panneau.
const MODELES: [&str; 6] = ["pivot", "glissière", "pivot glissant", "rotule", "cardan", "encastrement"];
/// Leurs icônes (5.00).
const MODELES_ICONES: [Icon; 6] = [Icon::DdlPivot, Icon::DdlGlissiere, Icon::DdlPivotGlissant, Icon::DdlRotule, Icon::DdlCardan, Icon::DdlSoudure];

/// Le modèle `k` : les rôles de ses deux types de slots (le premier mesuré depuis
/// le second), soudée ou non, ses degrés de liberté en simulation et à
/// l'assemblage, tous selon Z.
fn modele(k: usize) -> ((&'static str, &'static str), bool, Vec<Ddl>, Vec<Ddl>) {
    let d = |genre: &str, borne: bool, pas: Option<f32>, sim: bool| Ddl {
        genre: genre.into(),
        axe: [0.0, 0.0, 1.0],
        min: borne.then_some(-1.0),
        max: borne.then_some(0.0),
        pas,
        amortissement: sim.then_some(0.0),
    };
    let deux = |genre: &str, borne: bool, pas: Option<f32>| (vec![d(genre, borne, None, true)], vec![d(genre, borne, pas, false)]);
    match k {
        0 => (("axe", "trou"), false, deux("rotation", false, None).0, deux("rotation", false, None).1),
        1 => {
            let (s, a) = deux("translation", true, Some(0.01));
            (("tige", "fourreau"), false, s, a)
        }
        2 => {
            let (s, a) = deux("cylindrical", true, None);
            (("arbre", "alésage"), false, s, a)
        }
        3 => {
            let (s, a) = deux("ball", false, None);
            (("boule", "cuvette"), false, s, a)
        }
        // Le cardan (7.20) : la boule à ergots dans sa cloche fendue, inclinable de
        // 45° autour des deux axes du croisillon
        4 => {
            let (mut s, mut a) = deux("cardan", false, None);
            for x in s.iter_mut().chain(a.iter_mut()) {
                (x.min, x.max) = (Some(-45.0), Some(45.0));
            }
            (("ergots", "cloche"), false, s, a)
        }
        _ => (("tenon", "mortaise"), true, Vec::new(), Vec::new()),
    }
}

/// « de nom », ou « d'nom » devant une voyelle (4.10.1).
fn de(nom: &str) -> String {
    match nom.chars().next() {
        Some(c) if "aeiouyàâäéèêëîïôöûüœAEIOUYÀÂÉÈÊÎÔÛŒ".contains(c) => format!("d'{nom}"),
        _ => format!("de {nom}"),
    }
}

/// Ce que mesure un degré de liberté de la liaison `l`, dans le sens de sa
/// première paire (4.10) : « Course de -1 à 0 : tige de glissière mesurée depuis
/// fourreau de glissière… ». Rien pour une rotation sans bornes.
fn mesure(l: &Liaison, d: &Ddl, nom_type: &dyn Fn(&str) -> String) -> Option<String> {
    if d.genre == "cardan" {
        let bornes = match (d.min, d.max) {
            (Some(a), Some(b)) => format!("de {} à {}", fr(a as f64), fr(b as f64)),
            _ => "libre".into(),
        };
        let porte = match l.paires.first() {
            Some((a, z)) if a != z => format!(" ; « {} » porte l'axe a du croisillon, « {} » l'axe b", nom_type(z), nom_type(a)),
            _ => String::new(),
        };
        return Some(format!("Inclinaison {bornes} autour des deux axes du croisillon, perpendiculaires à l'axe (l'arbre) ; la rotation autour de l'arbre est transmise{porte}."));
    }
    let angle = d.genre == "rotation" || d.genre == "ball";
    let bornes = match (d.min, d.max) {
        (Some(a), Some(b)) => format!("de {} à {}", fr(a as f64), fr(b as f64)),
        _ if angle => return None,
        _ => "sans bornes (de -1 à 1)".into(),
    };
    let quoi = if angle { "Angle" } else { "Course" };
    let plus = if l.paires.len() > 1 { " (paire 1)" } else { "" };
    Some(match l.paires.first() {
        None => format!("{quoi} {bornes}, sans paire pour la lire."),
        Some((a, z)) if a == z => format!("{quoi} {bornes} : deux types identiques, comptée dans les deux sens."),
        Some((a, z)) if angle => format!("{quoi} {bornes}, de « {} » depuis « {} »{plus}, autour de l'axe.", nom_type(a), nom_type(z)),
        Some((a, z)) => format!("{quoi} {bornes}, de « {} » depuis « {} »{plus}, le long de l'axe ; négatif : le premier recule.", nom_type(a), nom_type(z)),
    })
}

/// Les degrés de liberté de simulation de `l`, tels qu'à l'assemblage (sans
/// amortissement) ; sans pas en simulation, celui de l'assemblage au même rang
/// est gardé (4.20.1).
fn comme_sim(l: &Liaison) -> Vec<Ddl> {
    l.ddl
        .iter()
        .enumerate()
        .map(|(k, d)| Ddl { amortissement: None, pas: d.pas.or_else(|| l.ddl_assemblage.get(k).and_then(|a| a.pas)), ..d.clone() })
        .collect()
}

/// Un nom libre parmi `pris` : `base`, sinon « base 2 », « base 3 »…
fn nom_libre(base: &str, pris: &[&str], base_libre: bool) -> String {
    let premier = if base_libre { 1 } else { 2 };
    (premier..).map(|n| if n == 1 { base.to_string() } else { format!("{base} {n}") }).find(|n| !pris.contains(&n.as_str())).unwrap_or_default()
}

fn genre_clair(g: &str) -> &str {
    GENRES.iter().find(|x| x.0 == g).map_or(g, |x| x.1)
}

/// La copie de travail de la méca.
pub(super) struct CopieMeca {
    pub meca: Meca,
    pub revision: u32,
}

/// Un geste du panneau Méca, appliqué après le dessin. Le booléen des degrés de
/// liberté : vrai pour ceux de l'assemblage.
pub(super) enum GesteMeca {
    Choisir(Option<String>),
    NouveauType,
    /// Une nouvelle liaison d'après un modèle (`MODELES`, avec ses deux types de
    /// slots), ou vide.
    NouvelleLiaison(Option<usize>),
    ModeleDebut,
    ModeleAnnuler,
    /// Échanger les deux types de la paire `i` : le sens de mesure s'inverse.
    InverserPaire(usize),
    /// Copier la liaison choisie, avec de nouveaux types de slots (4.20).
    Dupliquer,
    /// L'axe du degré de liberté `i` : X, Y, Z (0 à 2) ou inversé (3).
    AxeDdl(bool, usize, u8),
    /// Les degrés de liberté d'assemblage repris de ceux de simulation.
    CommeSim,
    /// Supprimer le type ou la liaison choisi.
    Supprimer,
    Souder(bool),
    /// Le choix d'une paire : l'ouvrir, y prendre un type, le fermer.
    PaireDebut,
    PaireType(String),
    PaireAnnuler,
    RetirerPaire(usize),
    AjouterDdl(bool),
    RetirerDdl(bool, usize),
    GenreDdl(bool, usize, &'static str),
    Enregistrer,
    Abandonner,
    /// Replier ou déplier la section `k` du panneau (4.80, voir `App::meca_plis`).
    Plier(usize),
}

/// « modifié le … », si la date est connue.
fn provenance(modifiee: &str) -> String {
    match modifiee.get(..10) {
        Some(d) => format!("modifié le {d}"),
        None if modifiee.is_empty() => "date inconnue".into(),
        None => format!("modifié le {modifiee}"),
    }
}

fn liaison<'a>(m: &'a mut Meca, id: &str) -> Result<&'a mut Liaison, String> {
    m.liaisons.iter_mut().find(|l| l.id == id).ok_or_else(|| "aucune liaison choisie".to_string())
}

fn liste(l: &mut Liaison, assemblage: bool) -> &mut Vec<Ddl> {
    if assemblage {
        &mut l.ddl_assemblage
    } else {
        &mut l.ddl
    }
}

fn borne(x: Option<f32>) -> String {
    x.map_or(String::new(), |v| fr(v as f64))
}

impl App {
    /// La méca montrée et modifiée : la copie de travail, sinon celle du catalogue.
    pub(super) fn meca_vue(&self) -> Option<&Meca> {
        self.meca_copie.as_ref().map(|x| &x.meca).or_else(|| self.catalogue.as_ref().and_then(|c| c.meca()))
    }

    /// Le contenu du panneau Méca (`c` : le catalogue, sorti de `self` le temps du
    /// dessin) ; rend le geste touché.
    pub(super) fn contenu_meca(&mut self, cx: &mut Cx, b: &mut Body, c: &Catalogue, nouvelle: &mut Option<Saisie>) -> Option<GesteMeca> {
        let m = match &self.meca_copie {
            Some(x) => x.meca.clone(),
            None => c.meca().cloned().unwrap_or_default(),
        };
        let mut geste = None;
        let g = |k: usize| sub_id(GESTES_MECA, k);
        if let Some(x) = self.meca_copie.as_ref().filter(|x| x.revision > 0) {
            cx.note(b, &format!("Copie de travail : {} modification{}.", x.revision, if x.revision > 1 { "s" } else { "" }));
            let abandon = if self.abandon_meca { "Confirmer l'abandon" } else { "Abandonner" };
            match cx.liens(b, g(0), &["Enregistrer", abandon]) {
                Some(0) => geste = Some(GesteMeca::Enregistrer),
                Some(_) => geste = Some(GesteMeca::Abandonner),
                None => {}
            }
        }
        if let Some(x) = &self.avis_meca {
            cx.note(b, x);
        }
        let nom_type = |id: &str| m.nom_type(id).map_or(id.to_string(), |n| n.to_string());
        let briques: Vec<&Brique> = c.briques().iter().chain(&c.sans_csg).collect();
        let choix = self.meca_choix.clone();
        // Les types de slots (4.80 : repliables, sur plusieurs colonnes quand le
        // panneau est assez large ; le type choisi s'ouvre sous sa rangée)
        let dp = cx.dp;
        let (bascule, nouveau) = cx.section_repliable(b, g(1), "TYPES DE SLOTS", !self.meca_plis[0], Some("Nouveau type"));
        if bascule {
            geste = Some(GesteMeca::Plier(0));
        }
        if nouveau {
            geste = Some(GesteMeca::NouveauType);
        }
        let usagers_de = |t: &TypeSlot| -> Vec<&str> { briques.iter().filter(|br| br.slots.iter().any(|s| s.type_id == t.id)).map(|br| br.nom.as_str()).collect() };
        let ecart = 12.0 * dp;
        let ncol = (((b.w + ecart) / (150.0 * dp + ecart)).floor() as usize).clamp(1, m.types.len().max(1));
        let lc = (b.w - ecart * (ncol as f32 - 1.0)) / ncol as f32;
        let rangees: Vec<&[TypeSlot]> = if self.meca_plis[0] { Vec::new() } else { m.types.chunks(ncol).collect() };
        for (rang, rangee) in rangees.into_iter().enumerate() {
            let y0 = b.y;
            let mut bas = y0;
            let mut ouvert: Option<&TypeSlot> = None;
            for (k, t) in rangee.iter().enumerate() {
                let i = rang * ncol + k;
                let est = choix.as_deref() == Some(t.id.as_str());
                let x = b.x + k as f32 * (lc + ecart);
                let zone = if ncol == 1 { (b.rect().x, b.rect().w) } else { (x - ecart / 2.0, lc + ecart) };
                b.y = y0;
                if cx.ligne_double_dans(b, sub_id(LIGNES_MECA, i), zone, (x, lc), &t.nom, None, &super::briques(usagers_de(t).len(), false), est, true) {
                    geste = Some(GesteMeca::Choisir(if est { None } else { Some(t.id.clone()) }));
                }
                bas = bas.max(b.y);
                if est {
                    ouvert = Some(t);
                }
            }
            b.y = bas;
            let Some(t) = ouvert else { continue };
            let usagers = usagers_de(t);
            rangee_champs(cx, b, &mut self.saisie, &mut self.clavier, nouvelle, |j| sub_id(CHAMPS_MECA, j), "nom", vec![(Champ::NomMeca, t.nom.clone())], 0, &t.id);
            cx.note(b, &format!("{} · {}", t.id, provenance(&t.modifiee)));
            if !usagers.is_empty() {
                cx.note(b, &format!("Utilisé par {}", usagers.join(", ")));
            }
            let cites: Vec<&str> = m.liaisons.iter().filter(|l| l.paires.iter().any(|(a, z)| *a == t.id || *z == t.id)).map(|l| l.nom.as_str()).collect();
            if !cites.is_empty() {
                cx.note(b, &format!("Cité par {}", cites.join(", ")));
            }
            if cx.liens(b, g(2), &["Supprimer le type"]).is_some() {
                geste = Some(GesteMeca::Supprimer);
            }
            b.y += 6.0 * cx.dp;
        }
        let inconnus = c.types_inconnus();
        if !inconnus.is_empty() && !self.meca_plis[0] {
            cx.section(b, "TYPES ABSENTS DE LA MÉCA");
            for (i, (t, br)) in inconnus.iter().enumerate() {
                let usage = if br.is_empty() { String::new() } else { format!("Utilisé par {}", br.join(", ")) };
                cx.ligne_double(b, sub_id(LIGNES_MECA, 200 + i), t, None, &usage, false);
            }
        }
        // Les liaisons (4.80 : repliables ; la liaison choisie, encadrée)
        let (bascule, nouvelle_l) = cx.section_repliable(b, g(3), "LIAISONS", !self.meca_plis[1], Some("Nouvelle liaison"));
        if bascule {
            geste = Some(GesteMeca::Plier(1));
        }
        if nouvelle_l {
            geste = Some(if self.choix_modele { GesteMeca::ModeleAnnuler } else { GesteMeca::ModeleDebut });
        }
        if self.choix_modele {
            cx.note(b, "Modèle de la nouvelle liaison, créée avec ses deux types de slots :");
            // Les modèles avec leur icône (5.00), puis Vide et Annuler
            let r: Vec<(Icon, &str)> = MODELES_ICONES.iter().copied().zip(MODELES).collect();
            if let Some(k) = cx.liens_icones(b, g(10), &r) {
                geste = Some(GesteMeca::NouvelleLiaison(Some(k)));
            }
            match cx.liens(b, g(11), &["Vide", "Annuler"]) {
                Some(0) => geste = Some(GesteMeca::NouvelleLiaison(None)),
                Some(_) => geste = Some(GesteMeca::ModeleAnnuler),
                None => {}
            }
        }
        let liaisons: &[Liaison] = if self.meca_plis[1] { &[] } else { &m.liaisons };
        for (i, l) in liaisons.iter().enumerate() {
            let est = choix.as_deref() == Some(l.id.as_str());
            let genre = if l.genre == "weld" { "soudée".to_string() } else { format!("{} ddl", l.ddl.len()) };
            // Choisie : son contenu en retrait, dans un cadre tracé à la fin
            let (bx, bw, y0) = (b.x, b.w, b.y);
            let retrait = if est { 12.0 * dp } else { 0.0 };
            // Choisie, le champ de son nom remplace la ligne (4.80.1)
            // L'icône de son genre devant le nom (4.90)
            let ic = 22.0 * dp;
            if !est {
                if cx.ligne_double_dans(b, sub_id(LIGNES_MECA, 300 + i), (b.rect().x, b.rect().w), (bx + ic + 10.0 * dp, bw - ic - 10.0 * dp), &l.nom, None, &genre, false, true) {
                    geste = Some(GesteMeca::Choisir(Some(l.id.clone())));
                }
                let teinte = cx.couleurs().texte;
                cx.icon(Rect::new(bx, y0 + (b.y - y0 - ic) / 2.0, ic, ic), icone_liaison(l), teinte);
            }
            let paires: Vec<String> = l.paires.iter().map(|(a, z)| format!("{} + {}", nom_type(a), nom_type(z))).collect();
            if !est {
                cx.note(b, &format!("Emboîte : {}", if paires.is_empty() { "rien".into() } else { paires.join(" ; ") }));
                if !l.ddl.is_empty() {
                    cx.note(b, &format!("Simulation : {}", ddls(&l.ddl)));
                }
                if !l.ddl_assemblage.is_empty() {
                    cx.note(b, &format!("Assemblage : {}", ddls(&l.ddl_assemblage)));
                }
                continue;
            }
            b.x = bx + retrait;
            b.w = bw - 2.0 * retrait;
            let cle = |rang: usize| move |j: usize| sub_id(CHAMPS_MECA, 16 + rang * 4 + j);
            // Le nom en tête du cadre, sans libellé ; un ✕ à droite quitte la liaison
            b.y += 8.0 * dp;
            let h = (cx.commande() * 0.8).round();
            if cx.icone_discrete(sub_id(LIGNES_MECA, 300 + i), Rect::new(b.x + b.w - h, b.y + 3.0 * dp, h, h), Icon::Close) {
                geste = Some(GesteMeca::Choisir(None));
            }
            let accent = cx.couleurs().accent;
            cx.icon(Rect::new(b.x, b.y + 3.0 * dp + (h - ic) / 2.0, ic, ic), icone_liaison(l), accent);
            b.x += ic + 10.0 * dp;
            b.w -= ic + 10.0 * dp + h + 4.0 * dp;
            rangee_champs(cx, b, &mut self.saisie, &mut self.clavier, nouvelle, cle(0), "", vec![(Champ::NomMeca, l.nom.clone())], 0, &l.id);
            b.x -= ic + 10.0 * dp;
            b.w += ic + 10.0 * dp + h + 4.0 * dp;
            cx.note(b, &format!("{} · {}", l.id, provenance(&l.modifiee)));
            let soudee = l.genre == "weld";
            cx.note(b, if soudee { "Soudée : rigide en simulation." } else { "Libre : ses degrés de liberté jouent en simulation." });
            if cx.liens(b, g(4), &[if soudee { "Rendre libre" } else { "Souder" }]).is_some() {
                geste = Some(GesteMeca::Souder(!soudee));
            }
            // Les paires
            let (bascule, _) = cx.section_repliable(b, g(13), "EMBOÎTE", !self.meca_plis[2], None);
            if bascule {
                geste = Some(GesteMeca::Plier(2));
            }
            if !self.meca_plis[2] {
                for (k, p) in paires.iter().enumerate() {
                    cx.note(b, &format!("{}. {p}", k + 1));
                }
            }
            match &self.paire {
                None if self.meca_plis[2] => {}
                None => {
                    let n = paires.len();
                    let mut r = vec!["Ajouter une paire".to_string()];
                    r.extend((0..n).map(|k| format!("Retirer la {}", k + 1)));
                    r.extend((0..n).map(|k| format!("Inverser la {}", k + 1)));
                    let r: Vec<&str> = r.iter().map(|x| x.as_str()).collect();
                    match cx.liens(b, g(5), &r) {
                        Some(0) => geste = Some(GesteMeca::PaireDebut),
                        Some(k) if k <= n => geste = Some(GesteMeca::RetirerPaire(k - 1)),
                        Some(k) => geste = Some(GesteMeca::InverserPaire(k - 1 - n)),
                        None => {}
                    }
                }
                Some(premier) => {
                    cx.note(b, &match premier {
                        None => "Premier type de la paire :".to_string(),
                        Some(a) => format!("{} + … : second type", nom_type(a)),
                    });
                    let mut r: Vec<&str> = m.types.iter().map(|t| t.nom.as_str()).collect();
                    r.push("Annuler");
                    match cx.liens(b, g(6), &r) {
                        Some(k) if k < m.types.len() => geste = Some(GesteMeca::PaireType(m.types[k].id.clone())),
                        Some(_) => geste = Some(GesteMeca::PaireAnnuler),
                        None => {}
                    }
                }
            }
            // Les degrés de liberté
            for (asm, ddl, titre) in [(false, &l.ddl, "SIMULATION"), (true, &l.ddl_assemblage, "ASSEMBLAGE")] {
                let a = asm as usize;
                let plie = self.meca_plis[3 + a];
                let (bascule, ajouter) = cx.section_repliable(b, g(7 + a), &format!("DDL {titre}"), !plie, Some("Ajouter"));
                if bascule {
                    geste = Some(GesteMeca::Plier(3 + a));
                }
                if ajouter {
                    geste = Some(GesteMeca::AjouterDdl(asm));
                }
                if plie {
                    continue;
                }
                if asm && !l.ddl.is_empty() && *ddl != comme_sim(l) && cx.liens(b, g(12), &["Comme en simulation"]).is_some() {
                    geste = Some(GesteMeca::CommeSim);
                }
                for (k, d) in ddl.iter().enumerate() {
                    // Le genre dans un interrupteur à icônes, la corbeille au bout (4.90)
                    let h = (cx.commande() * 0.8).round();
                    if cx.icone_discrete(g(17 + (a * 32 + k) * 2), Rect::new(b.x + b.w - h, b.y + 3.0 * dp, h, h), Icon::Corbeille) {
                        geste = Some(GesteMeca::RetirerDdl(asm, k));
                    }
                    let items: Vec<(Icon, &str)> = GENRES_ICONES.iter().map(|(g, i)| (*i, genre_clair(g))).collect();
                    let choisi = GENRES_ICONES.iter().position(|x| x.0 == d.genre).unwrap_or(usize::MAX);
                    if let Some(j) = cx.bascule_icones(b, g(16 + (a * 32 + k) * 2), &items, choisi) {
                        geste = Some(GesteMeca::GenreDdl(asm, k, GENRES_ICONES[j].0));
                    }
                    let rang = 1 + (a * 32 + k) * 3;
                    let axe: Vec<(Champ, String)> = (0..3).map(|j| (Champ::Ddl(asm, k, j), fr(d.axe[j] as f64))).collect();
                    rangee_champs(cx, b, &mut self.saisie, &mut self.clavier, nouvelle, cle(rang), "axe", axe, 0, &l.id);
                    if let Some(j) = cx.liens(b, g(200 + a * 32 + k), &["X", "Y", "Z", "Inverser"]) {
                        geste = Some(GesteMeca::AxeDdl(asm, k, j as u8));
                    }
                    // Deux lignes (4.80.1) : min et max, puis le pas (même clé qu'avant)
                    let bornes = vec![(Champ::Ddl(asm, k, 3), borne(d.min)), (Champ::Ddl(asm, k, 4), borne(d.max))];
                    rangee_champs(cx, b, &mut self.saisie, &mut self.clavier, nouvelle, cle(rang + 1), "min max", bornes, 0, &l.id);
                    let cle_pas = move |j: usize| sub_id(CHAMPS_MECA, 16 + (rang + 1) * 4 + 2 + j);
                    rangee_champs(cx, b, &mut self.saisie, &mut self.clavier, nouvelle, cle_pas, "pas", vec![(Champ::Ddl(asm, k, 5), borne(d.pas))], 0, &l.id);
                    if !asm {
                        rangee_champs(cx, b, &mut self.saisie, &mut self.clavier, nouvelle, cle(rang + 2), "amortis.", vec![(Champ::Ddl(asm, k, 6), borne(d.amortissement))], 0, &l.id);
                    }
                    if let Some(x) = mesure(l, d, &nom_type) {
                        cx.note(b, &x);
                    }
                }
                if ddl.is_empty() {
                    cx.note(b, "Aucun.");
                }
            }
            if !l.ddl.is_empty() || !l.ddl_assemblage.is_empty() {
                cx.note(b, "Axe dans le repère du slot ; min, max, pas vides : sans limite.");
            }
            match cx.liens_icones(b, g(9), &[(Icon::Copier, "Dupliquer"), (Icon::Corbeille, "Supprimer")]) {
                Some(0) => geste = Some(GesteMeca::Dupliquer),
                Some(_) => geste = Some(GesteMeca::Supprimer),
                None => {}
            }
            // Le cadre de la liaison choisie : couleur d'accent, arrondis du thème
            b.x = bx;
            b.w = bw;
            b.y += 4.0 * dp;
            let accent = cx.couleurs().accent;
            let rayon = cx.theme.rayon(cx.commande());
            cx.cadre(Rect::new(bx - 6.0 * dp, y0 + 1.0 * dp, bw + 12.0 * dp, b.y - y0 - 1.0 * dp), rayon, 1.5 * dp, accent);
            b.y += 8.0 * dp;
        }
        geste
    }

    /// Modifie la méca dans la copie de travail (créée au besoin) ; une révision de
    /// plus si elle change.
    fn changer_meca(&mut self, f: impl FnOnce(&mut Meca) -> Result<(), String>) -> Result<(), String> {
        let mut m = match &self.meca_copie {
            Some(x) => x.meca.clone(),
            None => self.catalogue.as_ref().and_then(|c| c.meca()).cloned().unwrap_or_default(),
        };
        let avant = m.clone();
        f(&mut m)?;
        if m != avant {
            let revision = self.meca_copie.as_ref().map_or(0, |x| x.revision) + 1;
            self.meca_copie = Some(CopieMeca { meca: m, revision });
            self.abandon_meca = false;
            self.garder_meca();
        }
        Ok(())
    }

    /// Garde sur le disque la copie de travail Méca telle qu'elle est (5.90),
    /// ou l'efface s'il n'y en a plus : une relance la retrouve.
    pub(super) fn garder_meca(&mut self) {
        let Some(d) = self.dossier.clone() else { return };
        if let Err(e) = Stock::new(d).garder_meca(self.meca_copie.as_ref().map(|x| (&x.meca, x.revision))) {
            self.avis_meca = Some(format!("copie de travail non gardée : {e}"));
        }
    }

    /// À la première lecture du stockage (5.90) : reprend la copie de travail
    /// Méca gardée avant la relance.
    pub(super) fn reprendre_meca(&mut self) {
        let Some(d) = self.dossier.clone() else { return };
        if self.meca_copie.is_some() {
            return;
        }
        if let Some((meca, revision)) = Stock::new(d).meca_gardee() {
            self.meca_copie = Some(CopieMeca { meca, revision: revision.max(1) });
            self.avis_meca = Some("Copie de travail de la méca reprise (non enregistrée) : Enregistrer ou Abandonner.".into());
        }
    }

    /// Les types de slots de la brique `br` que la méca enregistrée ne connaît pas
    /// (5.90) : (nom ou id, encore dans la copie de travail non enregistrée).
    pub(super) fn types_non_enregistres(&self, br: &crate::modele::Brique) -> Vec<(String, bool)> {
        let disque = self.catalogue.as_ref().and_then(|c| c.meca());
        let mut r: Vec<(String, bool)> = Vec::new();
        for s in &br.slots {
            if disque.is_some_and(|m| m.types.iter().any(|t| t.id == s.type_id)) {
                continue;
            }
            let copie = self.meca_copie.as_ref().and_then(|x| x.meca.types.iter().find(|t| t.id == s.type_id));
            let nom = copie.map_or(s.type_id.clone(), |t| format!("« {} »", t.nom));
            if !r.iter().any(|x| x.0 == nom) {
                r.push((nom, copie.is_some()));
            }
        }
        r
    }

    /// Un champ du panneau Méca : le nom du type ou de la liaison `id`, ou une valeur
    /// d'un de ses degrés de liberté (vide : sans limite).
    pub(super) fn modifier_meca(&mut self, id: &str, champ: &Champ, texte: &str) -> Result<(), String> {
        match *champ {
            Champ::NomMeca => {
                let t = texte.trim().to_string();
                if t.is_empty() {
                    return Err("le nom ne peut pas être vide".into());
                }
                self.changer_meca(|m| {
                    if let Some(x) = m.types.iter_mut().find(|x| x.id == id) {
                        x.nom = t;
                        return Ok(());
                    }
                    // 4.10 : les types nommés d'après la liaison (« tige de … »)
                    // suivent son nouveau nom.
                    let l = liaison(m, id)?;
                    let (ancien, cites) = (format!(" {}", de(&l.nom)), l.paires.iter().flat_map(|(a, z)| [a.clone(), z.clone()]).collect::<Vec<_>>());
                    l.nom = t.clone();
                    for x in m.types.iter_mut().filter(|x| cites.contains(&x.id)) {
                        if let Some(role) = x.nom.strip_suffix(&ancien) {
                            x.nom = format!("{role} {}", de(&t));
                        }
                    }
                    Ok(())
                })
            }
            Champ::Ddl(asm, i, k) => {
                let v = if texte.trim().is_empty() { None } else { Some(lire_nombre(texte)? as f32) };
                self.changer_meca(|m| {
                    let d = liste(liaison(m, id)?, asm).get_mut(i).ok_or("degré de liberté introuvable")?;
                    match k {
                        0..=2 => {
                            let mut a = d.axe;
                            a[k] = v.ok_or("l'axe a trois composantes")?;
                            if a == [0.0; 3] {
                                return Err("l'axe ne peut pas être nul".into());
                            }
                            d.axe = a;
                        }
                        3 => d.min = v,
                        4 => d.max = v,
                        5 if v.is_some_and(|p| p <= 0.0) => return Err("le pas est positif".into()),
                        5 => d.pas = v,
                        _ if v.is_some_and(|x| x < 0.0) => return Err("l'amortissement est positif ou nul".into()),
                        _ => d.amortissement = v,
                    }
                    if let (Some(a), Some(z)) = (d.min, d.max) {
                        if a > z {
                            return Err("min dépasse max".into());
                        }
                    }
                    Ok(())
                })
            }
            _ => Err("champ étranger à la méca".into()),
        }
    }

    /// Le type de slot ou la liaison choisi, et qui s'en sert : (briques, copies de
    /// travail, liaisons) pour un type.
    fn usages_type(&self, id: &str) -> (Vec<String>, usize, Vec<String>) {
        let sert = |br: &Brique| br.slots.iter().any(|s| s.type_id == id);
        let briques: Vec<String> = self.catalogue.as_ref().map(|c| c.briques().iter().chain(&c.sans_csg).filter(|b| sert(*b)).map(|b| b.nom.clone()).collect()).unwrap_or_default();
        let copies = self.verses.iter().filter_map(|v| v.edition.as_ref()).filter(|e| sert(&e.brique)).count();
        let liaisons: Vec<String> = self.meca_vue().map(|m| m.liaisons.iter().filter(|l| l.paires.iter().any(|(a, z)| a == id || z == id)).map(|l| l.nom.clone()).collect()).unwrap_or_default();
        (briques, copies, liaisons)
    }

    pub(super) fn geste_meca(&mut self, g: GesteMeca) -> Result<(), String> {
        if !matches!(g, GesteMeca::Abandonner) {
            self.abandon_meca = false;
        }
        let choix = self.meca_choix.clone().unwrap_or_default();
        let type_ = matches!(g, GesteMeca::NouveauType);
        match g {
            GesteMeca::Plier(k) => {
                if let Some(p) = self.meca_plis.get_mut(k) {
                    *p = !*p;
                }
            }
            GesteMeca::Choisir(x) => {
                self.meca_choix = x;
                self.paire = None;
            }
            GesteMeca::ModeleDebut => {
                self.choix_modele = true;
                self.paire = None;
            }
            GesteMeca::ModeleAnnuler => self.choix_modele = false,
            GesteMeca::NouveauType | GesteMeca::NouvelleLiaison(_) => {
                let modele_k = if let GesteMeca::NouvelleLiaison(k) = g { k } else { None };
                let mut pris: Vec<String> = self.meca_vue().map(|m| m.types.iter().map(|t| t.id.clone()).chain(m.liaisons.iter().map(|l| l.id.clone())).collect()).unwrap_or_default();
                let mut graine = self.graine;
                let mut libre = |prefixe: &str| {
                    let id = slots::id_libre(prefixe, |s| pris.iter().any(|x| x == s), &mut graine);
                    pris.push(id.clone());
                    id
                };
                let id = libre(if type_ { "st-" } else { "li-" });
                let ids_types = modele_k.map(|_| (libre("st-"), libre("st-")));
                self.graine = graine;
                let modifiee = String::new();
                let i = id.clone();
                self.changer_meca(move |m| {
                    if type_ {
                        m.types.push(TypeSlot { id: i, nom: "nouveau type".into(), modifiee });
                        return Ok(());
                    }
                    let Some((k, (ta, tb))) = modele_k.zip(ids_types) else {
                        m.liaisons.push(Liaison { id: i, nom: "nouvelle liaison".into(), genre: String::new(), paires: Vec::new(), ddl: Vec::new(), ddl_assemblage: Vec::new(), modifiee });
                        return Ok(());
                    };
                    // Un nom libre : « glissière », sinon « glissière 2 »…
                    let base = MODELES[k];
                    let nom = std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base} {n}"))).find(|n| !m.liaisons.iter().any(|l| &l.nom == n)).unwrap_or_default();
                    let ((ra, rb), soudee, ddl, ddl_assemblage) = modele(k);
                    m.types.push(TypeSlot { id: ta.clone(), nom: format!("{ra} {}", de(&nom)), modifiee: modifiee.clone() });
                    m.types.push(TypeSlot { id: tb.clone(), nom: format!("{rb} {}", de(&nom)), modifiee: modifiee.clone() });
                    m.liaisons.push(Liaison { id: i, nom, genre: if soudee { "weld".into() } else { String::new() }, paires: vec![(ta, tb)], ddl, ddl_assemblage, modifiee });
                    Ok(())
                })?;
                self.meca_choix = Some(id);
                self.paire = None;
                self.choix_modele = false;
            }
            GesteMeca::Dupliquer => {
                let src = self.meca_vue().and_then(|m| m.liaisons.iter().find(|l| l.id == choix)).cloned().ok_or("aucune liaison choisie")?;
                let mut types: Vec<String> = Vec::new();
                for (a, z) in &src.paires {
                    for t in [a, z] {
                        if !types.contains(t) {
                            types.push(t.clone());
                        }
                    }
                }
                let mut pris: Vec<String> = self.meca_vue().map(|m| m.types.iter().map(|t| t.id.clone()).chain(m.liaisons.iter().map(|l| l.id.clone())).collect()).unwrap_or_default();
                let mut graine = self.graine;
                let mut libre = |prefixe: &str| {
                    let id = slots::id_libre(prefixe, |s| pris.iter().any(|x| x == s), &mut graine);
                    pris.push(id.clone());
                    id
                };
                let id = libre("li-");
                let nouveaux: Vec<(String, String)> = types.iter().map(|t| (t.clone(), libre("st-"))).collect();
                self.graine = graine;
                let i = id.clone();
                self.changer_meca(move |m| {
                    let noms: Vec<&str> = m.liaisons.iter().map(|l| l.nom.as_str()).collect();
                    let nom = nom_libre(&src.nom, &noms, false);
                    let suffixe = format!(" {}", de(&src.nom));
                    for (ancien, neuf) in &nouveaux {
                        let n = m.nom_type(ancien).unwrap_or(ancien).to_string();
                        let n = match n.strip_suffix(&suffixe) {
                            Some(role) => format!("{role} {}", de(&nom)),
                            None => format!("{n} (copie)"),
                        };
                        m.types.push(TypeSlot { id: neuf.clone(), nom: n, modifiee: String::new() });
                    }
                    let neuf = |t: &String| nouveaux.iter().find(|(a, _)| a == t).map_or(t.clone(), |(_, n)| n.clone());
                    let paires = src.paires.iter().map(|(a, z)| (neuf(a), neuf(z))).collect();
                    m.liaisons.push(Liaison { id: i, nom, paires, modifiee: String::new(), ..src });
                    Ok(())
                })?;
                self.meca_choix = Some(id);
                self.paire = None;
            }
            GesteMeca::AxeDdl(asm, i, j) => self.changer_meca(|m| {
                let d = liste(liaison(m, &choix)?, asm).get_mut(i).ok_or("degré de liberté introuvable")?;
                d.axe = match j {
                    0 => [1.0, 0.0, 0.0],
                    1 => [0.0, 1.0, 0.0],
                    2 => [0.0, 0.0, 1.0],
                    _ => d.axe.map(|x| if x == 0.0 { 0.0 } else { -x }),
                };
                Ok(())
            })?,
            GesteMeca::CommeSim => self.changer_meca(|m| {
                let l = liaison(m, &choix)?;
                l.ddl_assemblage = comme_sim(l);
                Ok(())
            })?,
            GesteMeca::InverserPaire(i) => self.changer_meca(|m| {
                let l = liaison(m, &choix)?;
                let p = l.paires.get_mut(i).ok_or(format!("pas de paire {}", i + 1))?;
                std::mem::swap(&mut p.0, &mut p.1);
                Ok(())
            })?,
            GesteMeca::Supprimer => {
                let est_type = self.meca_vue().is_some_and(|m| m.types.iter().any(|t| t.id == choix));
                if est_type {
                    let (briques, copies, liaisons) = self.usages_type(&choix);
                    let mut usages = Vec::new();
                    if !briques.is_empty() {
                        usages.push(format!("{} brique{} ({})", briques.len(), if briques.len() > 1 { "s" } else { "" }, briques.join(", ")));
                    }
                    if copies > 0 {
                        usages.push(format!("{copies} copie{} de travail", if copies > 1 { "s" } else { "" }));
                    }
                    if !liaisons.is_empty() {
                        usages.push(format!("{} liaison{} ({})", liaisons.len(), if liaisons.len() > 1 { "s" } else { "" }, liaisons.join(", ")));
                    }
                    if !usages.is_empty() {
                        return Err(format!("Ce type sert encore : {}. Retire-le d'abord.", usages.join(", ")));
                    }
                    self.changer_meca(|m| {
                        m.types.retain(|t| t.id != choix);
                        Ok(())
                    })?;
                } else {
                    self.changer_meca(|m| {
                        liaison(m, &choix)?;
                        m.liaisons.retain(|l| l.id != choix);
                        Ok(())
                    })?;
                }
                self.meca_choix = None;
                self.paire = None;
            }
            GesteMeca::Souder(oui) => self.changer_meca(|m| {
                liaison(m, &choix)?.genre = if oui { "weld".into() } else { String::new() };
                Ok(())
            })?,
            GesteMeca::PaireDebut => self.paire = Some(None),
            GesteMeca::PaireAnnuler => self.paire = None,
            GesteMeca::PaireType(t) => match self.paire.take() {
                None => {}
                Some(None) => self.paire = Some(Some(t)),
                Some(Some(a)) => self.changer_meca(|m| {
                    let l = liaison(m, &choix)?;
                    if l.paires.iter().any(|(x, y)| (*x == a && *y == t) || (*x == t && *y == a)) {
                        return Err("cette paire y est déjà".into());
                    }
                    l.paires.push((a, t));
                    Ok(())
                })?,
            },
            GesteMeca::RetirerPaire(i) => self.changer_meca(|m| {
                let l = liaison(m, &choix)?;
                if i >= l.paires.len() {
                    return Err(format!("pas de paire {}", i + 1));
                }
                l.paires.remove(i);
                Ok(())
            })?,
            GesteMeca::AjouterDdl(asm) => self.changer_meca(|m| {
                liste(liaison(m, &choix)?, asm).push(Ddl { genre: "rotation".into(), axe: [0.0, 0.0, 1.0], min: None, max: None, pas: None, amortissement: if asm { None } else { Some(0.0) } });
                Ok(())
            })?,
            GesteMeca::RetirerDdl(asm, i) => self.changer_meca(|m| {
                let l = liste(liaison(m, &choix)?, asm);
                if i >= l.len() {
                    return Err(format!("pas de degré de liberté {}", i + 1));
                }
                l.remove(i);
                Ok(())
            })?,
            GesteMeca::GenreDdl(asm, i, genre) => self.changer_meca(|m| {
                liste(liaison(m, &choix)?, asm).get_mut(i).ok_or("degré de liberté introuvable")?.genre = genre.into();
                Ok(())
            })?,
            GesteMeca::Enregistrer => {
                let msg = self.enregistrer_meca()?;
                self.avis_meca = Some(msg);
            }
            GesteMeca::Abandonner => {
                if self.abandon_meca {
                    self.meca_copie = None;
                    self.abandon_meca = false;
                    self.paire = None;
                    self.garder_meca();
                    self.avis_meca = Some("Modifications de la méca abandonnées.".into());
                } else {
                    self.abandon_meca = true;
                }
            }
        }
        Ok(())
    }

    /// Écrit ce que la copie de travail change : les types et liaisons nouveaux ou
    /// modifiés (marqués `briques`, datés), et met à la corbeille ceux qu'elle a
    /// retirés.
    pub(super) fn enregistrer_meca(&mut self) -> Result<String, String> {
        if !self.valider_saisie() {
            return Err("valeur refusée dans le champ en cours".into());
        }
        let st = Stock::new(self.dossier.clone().ok_or("pas de dossier Briques")?);
        let Some(x) = self.meca_copie.take() else { return Ok("Rien à enregistrer.".into()) };
        // La copie gardée s'efface d'abord : relire ne doit pas la reprendre
        self.garder_meca();
        let avant = self.catalogue.as_ref().and_then(|c| c.meca()).cloned().unwrap_or_default();
        let date = stock::date_iso(maintenant_ms());
        let (mut ecrits, mut jetes) = (0, 0);
        let r = (|| -> Result<(), String> {
            for t in &x.meca.types {
                if avant.types.iter().find(|a| a.id == t.id) != Some(t) {
                    st.enregistrer_type_slot(&TypeSlot { modifiee: date.clone(), ..t.clone() })?;
                    ecrits += 1;
                }
            }
            for l in &x.meca.liaisons {
                if avant.liaisons.iter().find(|a| a.id == l.id) != Some(l) {
                    st.enregistrer_liaison(&Liaison { modifiee: date.clone(), ..l.clone() })?;
                    ecrits += 1;
                }
            }
            for a in avant.types.iter().filter(|a| !x.meca.types.iter().any(|t| t.id == a.id)) {
                st.jeter_type_slot(&a.id)?;
                jetes += 1;
            }
            for a in avant.liaisons.iter().filter(|a| !x.meca.liaisons.iter().any(|l| l.id == a.id)) {
                st.jeter_liaison(&a.id)?;
                jetes += 1;
            }
            Ok(())
        })();
        self.relire();
        if let Err(e) = r {
            // Ce qui est écrit l'est ; le reste attend dans la copie
            self.meca_copie = Some(x);
            self.garder_meca();
            return Err(e);
        }
        Ok(format!("Méca enregistrée : {ecrits} écrit{}, {jetes} à la corbeille.", if ecrits > 1 { "s" } else { "" }))
    }

    /// La méca pour le pilote : types et liaisons numérotés, la copie, le choix.
    fn decrire_meca(&self) -> String {
        let Some(m) = self.meca_vue() else { return "pas de méca".into() };
        let mut r = match &self.meca_copie {
            Some(x) => format!("méca : copie de travail, {} modifications", x.revision),
            None => "méca : pas de copie de travail".into(),
        };
        r += &format!(", choix {}\n", self.meca_choix.as_deref().unwrap_or("aucun"));
        for (i, t) in m.types.iter().enumerate() {
            r += &format!("type {} {} « {} » ({})\n", i + 1, t.id, t.nom, provenance(&t.modifiee));
        }
        for (i, l) in m.liaisons.iter().enumerate() {
            let paires: Vec<String> = l.paires.iter().map(|(a, z)| format!("{a}+{z}")).collect();
            r += &format!("liaison {} {} « {} » ({}){} ; paires {} ; sim [{}] ; asm [{}]\n", i + 1, l.id, l.nom, provenance(&l.modifiee), if l.genre == "weld" { ", soudée" } else { "" }, paires.join(" "), ddls_pilote(&l.ddl), ddls_pilote(&l.ddl_assemblage));
        }
        if let Some(p) = &self.paire {
            r += &format!("paire en cours : {}\n", p.as_deref().unwrap_or("premier type"));
        }
        if let Some(x) = &self.avis_meca {
            r += &format!("avis : {x}\n");
        }
        r
    }

    /// Les commandes `meca…` du pilote.
    pub(super) fn piloter_meca(&mut self, m: &[String]) -> Result<String, String> {
        let arg = |i: usize| m.get(i).map(|s| s.as_str()).unwrap_or("");
        let nombre = |i: usize| -> Result<usize, String> { arg(i).parse::<usize>().ok().filter(|n| *n > 0).ok_or(format!("« {} » : un numéro à partir de 1", arg(i))) };
        let types: Vec<String> = self.meca_vue().map(|x| x.types.iter().map(|t| t.id.clone()).collect()).unwrap_or_default();
        let un_type = |i: usize| -> Result<String, String> { types.get(nombre(i)? - 1).cloned().ok_or(format!("pas de type {}", arg(i))) };
        let g = match m[0].as_str() {
            "meca" => return Ok(self.decrire_meca()),
            "meca-replier" => {
                const NOMS: [&str; 5] = ["types", "liaisons", "emboite", "simulation", "assemblage"];
                let k = NOMS.iter().position(|x| *x == arg(1)).ok_or("meca-replier <types|liaisons|emboite|simulation|assemblage> [oui|non]")?;
                self.meca_plis[k] = match arg(2) {
                    "oui" => true,
                    "non" => false,
                    _ => !self.meca_plis[k],
                };
                let etat: Vec<String> = NOMS.iter().zip(self.meca_plis).map(|(n, p)| format!("{n} {}", if p { "replié" } else { "déplié" })).collect();
                return Ok(etat.join(" · "));
            }
            "meca-choisir" => match arg(1) {
                "aucun" => GesteMeca::Choisir(None),
                "type" => GesteMeca::Choisir(Some(un_type(2)?)),
                "liaison" => {
                    let l = self.meca_vue().and_then(|x| x.liaisons.get(nombre(2).ok()? - 1)).map(|l| l.id.clone());
                    GesteMeca::Choisir(Some(l.ok_or(format!("pas de liaison {}", arg(2)))?))
                }
                _ => return Err("meca-choisir <type n | liaison n | aucun>".into()),
            },
            "meca-nouveau" => match arg(1) {
                "type" => GesteMeca::NouveauType,
                "liaison" if m.len() <= 2 => GesteMeca::NouvelleLiaison(None),
                "liaison" => {
                    let nom = m[2..].join(" ");
                    GesteMeca::NouvelleLiaison(Some(MODELES.iter().position(|x| *x == nom).ok_or(format!("modèle : {}", MODELES.join(", ")))?))
                }
                _ => return Err(format!("meca-nouveau <type | liaison [{}]>", MODELES.join("|"))),
            },
            "meca-nom" => {
                let id = self.meca_choix.clone().ok_or("rien de choisi")?;
                self.modifier_meca(&id, &Champ::NomMeca, &m[1..].join(" "))?;
                return Ok(self.decrire_meca());
            }
            "meca-supprimer" => GesteMeca::Supprimer,
            "meca-dupliquer" => GesteMeca::Dupliquer,
            "meca-souder" => GesteMeca::Souder(arg(1) != "non"),
            "meca-paire" => match arg(1) {
                "ajouter" => {
                    let (a, z) = (un_type(2)?, un_type(3)?);
                    self.geste_meca(GesteMeca::PaireDebut)?;
                    self.geste_meca(GesteMeca::PaireType(a))?;
                    GesteMeca::PaireType(z)
                }
                "retirer" => GesteMeca::RetirerPaire(nombre(2)? - 1),
                "inverser" => GesteMeca::InverserPaire(nombre(2)? - 1),
                _ => return Err("meca-paire <ajouter n n | retirer i | inverser i>".into()),
            },
            "meca-ddl" => {
                let asm = match arg(1) {
                    "sim" => false,
                    "asm" => true,
                    _ => return Err("meca-ddl <sim|asm> <ajouter | retirer i | genre i g | axe i x y z | bornes i min max pas | amortissement i v> (- : sans limite)".into()),
                };
                let valeur = |i: usize| if arg(i) == "-" { String::new() } else { arg(i).to_string() };
                let direction = ["x", "y", "z", "inverser"].iter().position(|x| *x == arg(4));
                match arg(2) {
                    "comme-sim" if asm => GesteMeca::CommeSim,
                    "axe" if direction.is_some() => GesteMeca::AxeDdl(asm, nombre(3)? - 1, direction.unwrap_or(0) as u8),
                    "ajouter" => GesteMeca::AjouterDdl(asm),
                    "retirer" => GesteMeca::RetirerDdl(asm, nombre(3)? - 1),
                    "genre" => {
                        let g = GENRES.iter().find(|x| x.0 == arg(4) || x.1 == arg(4)).ok_or("genre : rotation, translation, rotule, cylindrique, cardan")?;
                        GesteMeca::GenreDdl(asm, nombre(3)? - 1, g.0)
                    }
                    quoi @ ("axe" | "bornes" | "amortissement") => {
                        let id = self.meca_choix.clone().ok_or("rien de choisi")?;
                        let i = nombre(3)? - 1;
                        let ks: &[usize] = match quoi {
                            "axe" => &[0, 1, 2],
                            "bornes" => &[3, 4, 5],
                            _ => &[6],
                        };
                        for (j, k) in ks.iter().enumerate() {
                            self.modifier_meca(&id, &Champ::Ddl(asm, i, *k), &valeur(4 + j))?;
                        }
                        return Ok(self.decrire_meca());
                    }
                    _ => return Err("meca-ddl <sim|asm> <ajouter|retirer|genre|axe|bornes|amortissement> …".into()),
                }
            }
            "meca-enregistrer" => GesteMeca::Enregistrer,
            "meca-abandonner" => {
                self.abandon_meca = true;
                GesteMeca::Abandonner
            }
            x => return Err(format!("commande méca inconnue : {x}")),
        };
        self.avis_meca = None;
        self.geste_meca(g)?;
        Ok(self.decrire_meca())
    }
}

/// Des degrés de liberté pour le pilote : « rotation 0 0 1 min..max pas amort ».
fn ddls_pilote(d: &[Ddl]) -> String {
    let o = |x: Option<f32>| x.map_or("-".to_string(), |v| v.to_string());
    d.iter().map(|x| format!("{} {} {} {} {}..{} pas {} amort {}", x.genre, x.axe[0], x.axe[1], x.axe[2], o(x.min), o(x.max), o(x.pas), o(x.amortissement))).collect::<Vec<_>>().join(" ; ")
}
