//! La métrologie dans les vues 3D (3.00) : l'icône du coin arme l'outil d'une
//! cellule Visualisation ou Modeleur ; un toucher sur la pièce y vise un point
//! et explore la face qui le porte (`crate::metrologie`). Deux mesures (A, B)
//! donnent leur distance, leurs écarts et l'angle de leurs normales ; une mesure
//! (ou le milieu des deux) se garde comme repère nommé, sur lequel la recette
//! oriente ou centre une étape.

use super::*;
use crate::metrologie::{self as metro, Adjacence, Affine, Face, Genre, V};

const DOIGT_METRO: Id = id("doigt-metrologie");
pub(super) const OUTIL_METRO: Id = id("outil-metrologie");
const LIENS_METRO: Id = id("liens-metrologie");
/// La couleur de la mesure B (A est à l'accent), et celle des repères.
const BLEU_B: Color = [0x4A, 0x9E, 0xFF, 255];
const VIOLET_REPERE: Color = [0xB0, 0x7C, 0xF0, 255];

/// Une mesure : la face visée, dans le repère de sa brique, et le passage de
/// ce repère à la scène.
#[derive(Clone)]
pub(super) struct Mesure {
    pub face: Face,
    pub monde: Affine,
    /// La taille de la pièce visée (sa diagonale), pour dessiner les normales.
    pub taille: f64,
    pub brique: String,
}

/// Un repère gardé : un point et une direction, dans le repère de la brique.
#[derive(Clone)]
pub(super) struct Repere {
    pub nom: String,
    pub point: V,
    pub axe: V,
    pub source: String,
    /// Le nom de la brique mesurée (le repère est dans son repère CSG).
    pub brique: String,
}

#[derive(Default)]
pub(super) struct Metrologie {
    /// Les cellules où l'outil est armé.
    pub actives: HashSet<CelluleId>,
    /// A, puis B.
    pub mesures: Vec<Mesure>,
    pub reperes: Vec<Repere>,
    /// Le dernier message (une visée manquée…).
    pub avis: Option<String>,
    cache: Vec<(usize, Arc<Adjacence>)>,
    doigt: Option<(CelluleId, Rect)>,
    numero: usize,
}

/// Un nombre à six décimales au plus, en français.
fn n4(x: f64) -> String {
    fin(x)
}

fn v4(v: V) -> String {
    v.iter().map(|x| n4(*x)).collect::<Vec<_>>().join(" ")
}

/// Ce qu'est une face, en clair.
pub(super) fn decrire(f: &Face) -> String {
    let fin = format!("centre {} · normale {}", v4(f.centre), v4(f.normale));
    match &f.genre {
        Genre::Point => format!("point {} · normale {}", v4(f.point), v4(f.normale)),
        Genre::Disque { d } => format!("disque Ø {} · {fin}", n4(*d)),
        Genre::Anneau { ext, int } => format!("anneau Ø {} / {} · {fin}", n4(*ext), n4(*int)),
        Genre::Plane { bords } => format!("face plane ({bords} bord{}, aire {}) · {fin}", if *bords > 1 { "s" } else { "" }, n4(f.aire)),
    }
}

/// Le quaternion d'une instance en matrice (comme `placement`).
fn matrice_quat(q: [f32; 4]) -> [[f64; 3]; 3] {
    let n = q.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
    let [x, y, z, w] = if n > 1e-9 { q.map(|c| c as f64 / n) } else { [0.0, 0.0, 0.0, 1.0] };
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// Ce que l'étape `id` subit au-dessus d'elle, jusqu'à la racine ou, hors de
/// l'arbre, jusqu'à la plus haute chose qui la contient (posée alors dans le
/// repère de la brique) : le passage de son repère à celui de la brique.
pub(super) fn chaine_parents(a: &Arbre, id: &str) -> Result<Affine, String> {
    let dans = structure::dans_l_arbre(a);
    let mut g = Affine::IDENTITE;
    let mut cur = id.to_string();
    let mut garde = 0;
    while cur != a.racine {
        // Dans l'arbre, seuls comptent les parents de l'arbre ; hors de l'arbre,
        // toutes les choses qui la contiennent
        let hors = !dans.contains(&cur);
        let parents: Vec<&Etape> = a.etapes.iter().filter(|e| (hors || dans.contains(&e.id)) && e.renvois.iter().any(|(_, r)| *r == cur)).collect();
        match parents.as_slice() {
            [] if hors => break,
            [p] => {
                if p.genre == "repeat" {
                    return Err("une répétition la contient : sa place n'est pas unique".into());
                }
                g = metro::transformation(p.translation, p.rotation, p.echelle).apres(&g);
                cur = p.id.clone();
            }
            [] => return Err("étape sans parent dans l'arbre".into()),
            _ => return Err("plusieurs choses l'utilisent : sa place n'est pas unique".into()),
        }
        garde += 1;
        if garde > a.etapes.len() {
            return Err("l'arbre boucle".into());
        }
    }
    Ok(g)
}

impl App {
    /// L'outil peut-il servir dans cette cellule ?
    pub(super) fn metro_possible(&self, f: CelluleId) -> bool {
        self.en_3d(f) && matches!(self.mode(f), 0 | MODE_MODELEUR)
    }

    /// Les pièces que l'outil vise dans la cellule : le maillage de la brique
    /// entière (copie de travail), sinon chaque instance de l'assemblage ; avec
    /// le passage maillage → scène, le décalage du maillage, et le nom.
    fn pieces_metro(&self, f: CelluleId) -> Vec<(Arc<Maillage>, Affine, String)> {
        let Some(v) = self.verse_de(f) else { return Vec::new() };
        let maillage = |c: &String| self.rendus.get(c).and_then(|r| r.maillage.clone());
        if let Some(e) = &v.edition {
            return maillage(&self.cle_prete(e.cle())).map(|m| (m, Affine::IDENTITE, e.brique.nom.clone())).into_iter().collect();
        }
        let k = &v.assemblage;
        k.instances
            .iter()
            .filter_map(|i| {
                let b = k.briques.iter().find(|b| b.id == i.brique)?;
                let m = maillage(&cle(b))?;
                Some((m, Affine { m: matrice_quat(i.rotation), t: i.position.map(|x| x as f64) }, b.nom.clone()))
            })
            .collect()
    }

    fn adjacence_de(&mut self, m: &Arc<Maillage>) -> Arc<Adjacence> {
        let cle = Arc::as_ptr(m) as usize;
        if let Some((_, a)) = self.metro.cache.iter().find(|(k, _)| *k == cle) {
            return a.clone();
        }
        let a = Arc::new(metro::adjacence(m));
        if self.metro.cache.len() >= 8 {
            self.metro.cache.remove(0);
        }
        self.metro.cache.push((cle, a.clone()));
        a
    }

    /// Vise le long d'un rayon de la scène : la face la plus proche devient une
    /// mesure (A, puis B ; une troisième recommence à A).
    fn viser_rayon(&mut self, f: CelluleId, o: [f64; 3], d: [f64; 3]) -> Result<String, String> {
        let mut mieux: Option<(f64, Mesure)> = None;
        for (m, pose, nom) in self.pieces_metro(f) {
            let adj = self.adjacence_de(&m);
            let Some(inv) = pose.inverse() else { continue };
            let (lo, ld) = (inv.appliquer(o), inv.lineaire(d));
            let Some((t, x)) = metro::viser(&adj, lo, ld) else { continue };
            if mieux.as_ref().is_some_and(|(y, _)| *y <= x) {
                continue;
            }
            let dec: V = m.decalage.map(|c| c as f64);
            let mut face = metro::face(&adj, t, metro::plus(lo, metro::fois(ld, x)));
            // Dans le repère de la brique
            face.point = metro::plus(face.point, dec);
            face.centre = metro::plus(face.centre, dec);
            for b in &mut face.bords {
                for p in b.iter_mut() {
                    *p = metro::plus(*p, dec);
                }
            }
            let monde = pose.apres(&Affine { m: Affine::IDENTITE.m, t: metro::fois(dec, -1.0) });
            let taille = metro::norme(metro::moins(adj.max, adj.min));
            mieux = Some((x, Mesure { face, monde, taille, brique: nom }));
        }
        let Some((_, m)) = mieux else {
            return Err("rien sous le doigt".into());
        };
        if self.metro.mesures.len() >= 2 {
            self.metro.mesures.clear();
        }
        let texte = format!("{} : {}", ["A", "B"][self.metro.mesures.len()], decrire(&m.face));
        self.metro.mesures.push(m);
        self.metro.avis = None;
        Ok(texte)
    }

    /// Un toucher en (x, y) dans la vue de la cellule.
    fn viser_metro(&mut self, f: CelluleId, c: Rect, x: f32, y: f32) -> Result<String, String> {
        let cam = self.cellules.get(&f).ok_or("cellule inconnue")?.cam;
        let (o, d) = super::assembleur::rayon(&cam, c, x, y);
        self.viser_rayon(f, o, d)
    }

    /// Les doigts posés dans une cellule où l'outil est armé : un toucher sans
    /// glisser vise ; un glisser ou un second doigt rend la vue à la caméra.
    pub(super) fn gestes_metrologie(&mut self, cx: &mut Cx, zones: &[(CelluleId, Rect)], neufs: &[(i32, f32, f32)]) {
        if self.metro.doigt.is_none() && cx.ui.doigts() == 1 {
            for &(doigt, x, y) in neufs {
                let Some(&(f, c)) = zones.iter().find(|(f, c)| self.metro.actives.contains(f) && self.metro_possible(*f) && c.contains(x, y)) else { continue };
                cx.ui.capturer(doigt, DOIGT_METRO);
                self.metro.doigt = Some((f, c));
                break;
            }
        }
        let Some((f, c)) = self.metro.doigt else { return };
        if let Some((x, y, glisse)) = cx.ui.lache(DOIGT_METRO) {
            self.metro.doigt = None;
            if !glisse {
                self.active = f;
                if let Err(e) = self.viser_metro(f, c, x, y) {
                    self.metro.avis = Some(e);
                }
            }
            return;
        }
        match cx.ui.suivi(DOIGT_METRO) {
            Some(d) if !d.moved && cx.ui.doigts() <= 1 => {}
            Some(_) => {
                cx.ui.rendre(DOIGT_METRO);
                self.metro.doigt = None;
            }
            None => self.metro.doigt = None,
        }
    }

    /// Le repère de la mesure A, B, ou du milieu des deux (son axe va de A à B).
    fn garder_repere(&mut self, quoi: usize) -> Result<String, String> {
        let m = &self.metro.mesures;
        let brique = match (quoi, m.as_slice()) {
            (1, [_, b]) => b.brique.clone(),
            (_, [a, ..]) => a.brique.clone(),
            _ => String::new(),
        };
        let (point, axe, source) = match (quoi, m.as_slice()) {
            (0, [a, ..]) => (a.face.centre, a.face.normale, format!("A, {}", decrire(&a.face))),
            (1, [_, b]) => (b.face.centre, b.face.normale, format!("B, {}", decrire(&b.face))),
            (2, [a, b]) => {
                // B ramené dans le repère de la brique de A
                let bm = a.monde.inverse().map(|i| i.appliquer(b.monde.appliquer(b.face.centre))).unwrap_or(b.face.centre);
                let axe = metro::unitaire(metro::moins(bm, a.face.centre));
                if metro::norme(axe) < 0.5 {
                    return Err("A et B sont confondus : pas d'axe pour leur milieu".into());
                }
                (metro::fois(metro::plus(a.face.centre, bm), 0.5), axe, format!("milieu de A et B, longueur {}", n4(metro::norme(metro::moins(bm, a.face.centre)))))
            }
            _ => return Err("pas de mesure pour ce repère".into()),
        };
        self.metro.numero += 1;
        let nom = format!("r{}", self.metro.numero);
        self.metro.reperes.push(Repere { nom: nom.clone(), point, axe, source, brique });
        Ok(format!("repère {nom} : point {} · axe {}", v4(point), v4(axe)))
    }

    /// Oriente (l'axe Z de l'étape sur l'axe du repère, son origine gardée) ou
    /// centre (son origine sur le point du repère) l'étape `etape` de la copie
    /// de travail du verse `vi`, dans l'ordre de `csg::placer`.
    pub(super) fn appliquer_repere(&mut self, vi: usize, etape: &str, k: usize, orienter: bool) -> Result<(), String> {
        let r = self.metro.reperes.get(k).cloned().ok_or("repère inconnu")?;
        let a = self.verses.get(vi).and_then(|v| v.edition.as_ref()).and_then(|e| e.brique.csg.as_ref()).ok_or("pas de copie de travail")?;
        let parent = chaine_parents(a, etape)?;
        let inv = parent.inverse().ok_or("une chose parente est aplatie (échelle nulle)")?;
        let (c, n) = (inv.appliquer(r.point), metro::unitaire(inv.lineaire(r.axe)));
        let e = a.etape(etape).ok_or("étape inconnue")?;
        let (t0, r0, s0) = (e.translation, e.rotation, e.echelle);
        if s0.contains(&0.0) {
            return Err("l'étape est aplatie (échelle nulle)".into());
        }
        let (t, rot) = if orienter {
            // L'origine reste où elle est ; l'échelle déforme l'axe
            let o = metro::transformation(t0, r0, s0).appliquer([0.0; 3]);
            let rot = metro::orienter_z([n[0] / s0[0], n[1] / s0[1], n[2] / s0[2]]).ok_or("axe du repère nul")?;
            (metro::centrer(o, rot, s0).ok_or("échelle nulle")?, rot)
        } else {
            (metro::centrer(c, r0, s0).ok_or("échelle nulle")?, r0)
        };
        let id = etape.to_string();
        self.structurer(vi, |a, _| {
            let e = a.etapes.iter_mut().find(|x| x.id == id).ok_or("étape inconnue")?;
            e.translation = t;
            e.rotation = rot;
            Ok(Some(id.clone()))
        })
    }

    /// La position et l'orientation d'un slot posé sur le repère de rang `k` :
    /// son origine sur le point, son axe Z selon l'axe du repère (à l'opposé si
    /// `inverse`). Le repère doit venir de la brique `brique`.
    pub(super) fn slot_sur_repere(&self, k: usize, inverse: bool, brique: &str) -> Result<([f64; 3], [f64; 4]), String> {
        let r = self.metro.reperes.get(k).ok_or("repère inconnu")?;
        if r.brique != brique {
            return Err(format!("{} a été pris sur « {} », pas sur « {brique} »", r.nom, r.brique));
        }
        let axe = if inverse { metro::fois(r.axe, -1.0) } else { r.axe };
        Ok((r.point, crate::slots::depuis_z(axe)))
    }

    /// L'icône de l'outil, dans le coin de la cellule (à l'accent s'il est armé).
    pub(super) fn icone_metrologie(&mut self, cx: &mut Cx, f: CelluleId, r: Rect) {
        if !self.metro_possible(f) {
            return;
        }
        let arme = self.metro.actives.contains(&f);
        if cx.icone_discrete(sub_id(OUTIL_METRO, f as usize), r, Icon::Metrologie) {
            self.active = f;
            if arme {
                self.metro.actives.remove(&f);
            } else {
                self.metro.actives.insert(f);
            }
        }
        if arme {
            let accent = cx.couleurs().accent;
            cx.icon(r.inset(r.w * 0.22), Icon::Metrologie, accent);
        }
    }

    /// Les mesures et les repères par-dessus la vue, et leur lecture en bas à
    /// gauche, avec ses liens.
    pub(super) fn dessiner_metrologie(&mut self, cx: &mut Cx, f: CelluleId, c: Rect) {
        if !self.metro.actives.contains(&f) || !self.metro_possible(f) {
            return;
        }
        let Some(cel) = self.cellules.get(&f) else { return };
        let (_, mvp, _) = vue(&cel.cam, c);
        let (dp, col) = (cx.dp, cx.couleurs());
        let proj = |p: V| -> Option<[f32; 2]> {
            let p = p.map(|x| x as f32);
            let x = mvp[0] * p[0] + mvp[4] * p[1] + mvp[8] * p[2] + mvp[12];
            let y = mvp[1] * p[0] + mvp[5] * p[1] + mvp[9] * p[2] + mvp[13];
            let w = mvp[3] * p[0] + mvp[7] * p[1] + mvp[11] * p[2] + mvp[15];
            (w > 0.03).then(|| [c.x + (x / w + 1.0) / 2.0 * c.w, c.y + (1.0 - y / w) / 2.0 * c.h])
        };
        cx.clip(Some(c));
        let mesures = self.metro.mesures.clone();
        for (k, m) in mesures.iter().enumerate() {
            let teinte = if k == 0 { col.accent } else { BLEU_B };
            let w = |p: V| m.monde.appliquer(p);
            for b in &m.face.bords {
                for i in 0..b.len() {
                    if let (Some(p), Some(q)) = (proj(w(b[i])), proj(w(b[(i + 1) % b.len()]))) {
                        cx.dl.line(p, q, 2.5 * dp, teinte);
                    }
                }
            }
            let l = match m.face.genre {
                Genre::Disque { d } | Genre::Anneau { ext: d, .. } => 0.6 * d,
                _ => 0.08 * m.taille,
            };
            let bout = metro::plus(m.face.centre, metro::fois(m.face.normale, l));
            if let (Some(p), Some(q)) = (proj(w(m.face.centre)), proj(w(bout))) {
                cx.dl.line(p, q, 2.0 * dp, teinte);
                cx.dl.secteur(q, 0.0, 3.5 * dp, 0.0, std::f32::consts::TAU, 0.0, teinte);
                cx.dl.secteur(p, 0.0, 5.0 * dp, 0.0, std::f32::consts::TAU, 0.0, teinte);
                cx.text_at(p[0] + 8.0 * dp, p[1] - 10.0 * dp, ["A", "B"][k], 14.0, teinte);
            }
        }
        if let [a, b] = mesures.as_slice() {
            if let (Some(p), Some(q)) = (proj(a.monde.appliquer(a.face.centre)), proj(b.monde.appliquer(b.face.centre))) {
                cx.dl.line(p, q, 1.5 * dp, col.pale);
            }
        }
        // Les repères, dans le repère de la brique de la première pièce
        let pose = self.pieces_metro(f).first().map(|(m, p, _)| p.apres(&Affine { m: Affine::IDENTITE.m, t: m.decalage.map(|x| -(x as f64)) }));
        if let Some(pose) = pose {
            for r in &self.metro.reperes {
                let l = mesures.first().map_or(0.1, |m| 0.08 * m.taille);
                if let (Some(p), Some(q)) = (proj(pose.appliquer(r.point)), proj(pose.appliquer(metro::plus(r.point, metro::fois(r.axe, l))))) {
                    cx.dl.line(p, q, 2.0 * dp, VIOLET_REPERE);
                    cx.dl.secteur(p, 0.0, 4.0 * dp, 0.0, std::f32::consts::TAU, 0.0, VIOLET_REPERE);
                    cx.text_at(p[0] + 8.0 * dp, p[1] + 10.0 * dp, &r.nom, 13.0, VIOLET_REPERE);
                }
            }
        }
        // La lecture
        let mut lignes: Vec<(String, Color)> = Vec::new();
        match mesures.as_slice() {
            [] => lignes.push(("Toucher la pièce : une face plane (disque, anneau…) ou un point d'une surface courbe.".into(), col.pale)),
            l => {
                for (k, m) in l.iter().enumerate() {
                    lignes.push((format!("{} : {}", ["A", "B"][k], decrire(&m.face)), if k == 0 { col.accent } else { BLEU_B }));
                }
            }
        }
        if let [a, b] = mesures.as_slice() {
            let (pa, pb) = (a.monde.appliquer(a.face.centre), b.monde.appliquer(b.face.centre));
            let delta = a.monde.inverse().map_or(metro::moins(pb, pa), |i| metro::moins(i.appliquer(pb), a.face.centre));
            let angle = metro::scal(metro::unitaire(a.monde.lineaire(a.face.normale)), metro::unitaire(b.monde.lineaire(b.face.normale))).clamp(-1.0, 1.0).acos().to_degrees();
            lignes.push((format!("A–B : {} · écarts {} · normales à {}°", n4(metro::norme(metro::moins(pb, pa))), v4(delta), n4(angle)), col.texte));
        }
        if !self.metro.reperes.is_empty() {
            let noms: Vec<String> = self.metro.reperes.iter().map(|r| r.nom.clone()).collect();
            lignes.push((format!("Repères : {} (la recette s'en sert)", noms.join(", ")), VIOLET_REPERE));
        }
        if let Some(a) = &self.metro.avis {
            lignes.push((a.clone(), [0xE0, 0x50, 0x40, 255]));
        }
        let mut liens: Vec<&str> = Vec::new();
        if !mesures.is_empty() {
            liens.push("Repère A");
        }
        if mesures.len() == 2 {
            liens.extend(["Repère B", "Repère milieu"]);
        }
        if !mesures.is_empty() {
            liens.push("Effacer");
        }
        if !self.metro.reperes.is_empty() {
            liens.push("Oublier les repères");
        }
        let pad = cx.pad();
        let largeur = (c.w - 2.0 * pad - 16.0 * dp).max(60.0 * dp);
        let mut coupees: Vec<(String, Color)> = Vec::new();
        for (t, teinte) in lignes {
            let mut l = String::new();
            for mot in t.split(' ') {
                if !l.is_empty() && cx.measure(&format!("{l} {mot}"), 12.0) > largeur {
                    coupees.push((std::mem::take(&mut l), teinte));
                }
                if !l.is_empty() {
                    l.push(' ');
                }
                l.push_str(mot);
            }
            coupees.push((l, teinte));
        }
        // Les liens, en rangées qui tiennent dans la largeur
        let (h, hl, ecart) = (15.0 * dp, 24.0 * dp, 14.0 * dp);
        let mut rangs: Vec<Vec<(usize, f32)>> = Vec::new();
        let mut x_r = 0.0;
        for (i, l) in liens.iter().enumerate() {
            let w = cx.measure(l, 13.0);
            if rangs.is_empty() || (x_r > 0.0 && x_r + w > largeur) {
                rangs.push(Vec::new());
                x_r = 0.0;
            }
            rangs.last_mut().unwrap().push((i, x_r));
            x_r += w + ecart;
        }
        let total = coupees.len() as f32 * h + rangs.len() as f32 * hl;
        let bas = c.bottom() - pad;
        let mut large: f32 = 0.0;
        for (t, _) in &coupees {
            large = large.max(cx.measure(t, 12.0));
        }
        for r in &rangs {
            if let Some(&(i, x)) = r.last() {
                large = large.max(x + cx.measure(liens[i], 13.0));
            }
        }
        let mut fond = col.surface;
        fond[3] = 200;
        cx.dl.rrect(Rect::new(c.x + pad - 6.0 * dp, bas - total - 4.0 * dp, large.min(largeur) + 12.0 * dp, total + 8.0 * dp), 6.0 * dp, fond);
        let mut y = bas - total + h / 2.0;
        for (t, teinte) in &coupees {
            cx.text_at(c.x + pad, y, t, 12.0, *teinte);
            y += h;
        }
        let mut touche = None;
        for (j, rang) in rangs.iter().enumerate() {
            let yl = bas - (rangs.len() - j) as f32 * hl;
            for &(i, xr) in rang {
                let (l, x) = (liens[i], c.x + pad + xr);
                let w = cx.measure(l, 13.0);
                let kid = sub_id(LIENS_METRO, f as usize * 16 + i);
                if cx.ui.click(kid, Rect::new(x - 6.0 * dp, yl, w + 12.0 * dp, hl), None) {
                    touche = Some(l);
                }
                let t = if cx.ui.pressed(kid) { col.texte } else { col.accent };
                cx.text_at(x, yl + hl / 2.0, l, 13.0, t);
            }
        }
        cx.clip(None);
        let r = match touche {
            Some("Repère A") => self.garder_repere(0).map(|_| ()),
            Some("Repère B") => self.garder_repere(1).map(|_| ()),
            Some("Repère milieu") => self.garder_repere(2).map(|_| ()),
            Some("Effacer") => {
                self.metro.mesures.clear();
                self.metro.avis = None;
                Ok(())
            }
            Some(_) => {
                self.metro.reperes.clear();
                Ok(())
            }
            None => Ok(()),
        };
        if let Err(e) = r {
            self.metro.avis = Some(e);
        }
    }

    /// Le pilote : `mesure`, `mesure-outil [oui|non]`, `mesure-viser x y`,
    /// `mesure-rayon ox oy oz dx dy dz` (repère de la brique de la première
    /// pièce), `mesure-effacer`, `repere <a|b|milieu>`, `reperes`,
    /// `repere-oublier`, `repere-appliquer <rN> <orienter|centrer> [étape]`.
    pub(super) fn piloter_metrologie(&mut self, m: &[String]) -> Result<String, String> {
        let f = self.active;
        let nombre = |i: usize| -> Result<f64, String> { m.get(i).ok_or(format!("{} : valeur manquante", m[0])).and_then(|x| lire_nombre(x)) };
        let etat = |s: &App| -> String {
            let mut l = vec![format!("outil : {}", if s.metro.actives.contains(&f) { "armé dans la cellule active" } else { "désarmé dans la cellule active" })];
            for (k, x) in s.metro.mesures.iter().enumerate() {
                l.push(format!("{} : {} ({})", ["A", "B"][k], decrire(&x.face), x.brique));
            }
            if let [a, b] = s.metro.mesures.as_slice() {
                let (pa, pb) = (a.monde.appliquer(a.face.centre), b.monde.appliquer(b.face.centre));
                l.push(format!("A–B : {}", n4(metro::norme(metro::moins(pb, pa)))));
            }
            for r in &s.metro.reperes {
                l.push(format!("{} : point {} · axe {} ({} ; sur « {} »)", r.nom, v4(r.point), v4(r.axe), r.source, r.brique));
            }
            if let Some(a) = &s.metro.avis {
                l.push(format!("avis : {a}"));
            }
            l.join("\n")
        };
        match m[0].as_str() {
            "mesure" | "reperes" => Ok(etat(self)),
            "mesure-outil" => {
                if !self.metro_possible(f) {
                    return Err("l'outil sert dans une cellule Visualisation ou Modeleur en 3D".into());
                }
                let arme = match m.get(1).map(String::as_str) {
                    Some("oui") => true,
                    Some("non") => false,
                    _ => !self.metro.actives.contains(&f),
                };
                if arme {
                    self.metro.actives.insert(f);
                } else {
                    self.metro.actives.remove(&f);
                }
                Ok(etat(self))
            }
            "mesure-viser" => {
                let (x, y) = (nombre(1)? as f32, nombre(2)? as f32);
                let c = self.surface.placees().into_iter().find(|p| p.id == f).map(|p| p.contenu).ok_or("cellule active introuvable")?;
                self.viser_metro(f, c, x, y).map(|t| format!("{t}\n{}", etat(self)))
            }
            "mesure-rayon" => {
                let v: Vec<f64> = (1..=6).map(nombre).collect::<Result<_, _>>()?;
                let (m0, pose, _) = self.pieces_metro(f).into_iter().next().ok_or("aucune pièce dans la cellule active")?;
                let monde = pose.apres(&Affine { m: Affine::IDENTITE.m, t: m0.decalage.map(|x| -(x as f64)) });
                let (o, d) = (monde.appliquer([v[0], v[1], v[2]]), metro::unitaire(monde.lineaire([v[3], v[4], v[5]])));
                self.viser_rayon(f, o, d).map(|t| format!("{t}\n{}", etat(self)))
            }
            "mesure-effacer" => {
                self.metro.mesures.clear();
                self.metro.avis = None;
                Ok(etat(self))
            }
            "repere" => {
                let k = match m.get(1).map(String::as_str) {
                    Some("a") => 0,
                    Some("b") => 1,
                    Some("milieu") => 2,
                    _ => return Err("repere <a|b|milieu>".into()),
                };
                self.garder_repere(k)
            }
            "repere-oublier" => {
                self.metro.reperes.clear();
                Ok(etat(self))
            }
            "repere-appliquer" => {
                let usage = "repere-appliquer <rN> <orienter|centrer> [étape]";
                let nom = m.get(1).ok_or(usage)?;
                let k = self.metro.reperes.iter().position(|r| &r.nom == nom).ok_or(format!("repère {nom} inconnu"))?;
                let orienter = match m.get(2).map(String::as_str) {
                    Some("orienter") => true,
                    Some("centrer") => false,
                    _ => return Err(usage.into()),
                };
                let vi = self.cellules.get(&f).map(|c| c.verse).ok_or("cellule inconnue")?;
                let etape = match m.get(3) {
                    Some(e) => e.clone(),
                    None => self
                        .ligne_recette
                        .as_ref()
                        .filter(|l| l.verse == vi)
                        .map(|l| l.etape.clone())
                        .or_else(|| self.verses.get(vi).and_then(|v| v.edition.as_ref()).and_then(|e| e.choisie.clone()))
                        .ok_or("aucune étape choisie")?,
                };
                self.appliquer_repere(vi, &etape, k, orienter)?;
                let e = self.verses.get(vi).and_then(|v| v.edition.as_ref()).and_then(|e| e.brique.csg.as_ref()).and_then(|a| a.etape(&etape)).ok_or("étape inconnue")?;
                Ok(format!("{etape} : déplacer {} · tourner {}", v4(e.translation), v4(e.rotation)))
            }
            _ => Err("commande de métrologie inconnue".into()),
        }
    }
}
