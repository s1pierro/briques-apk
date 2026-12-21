//! L'import d'un maillage (fichier OBJ de `Briques/import`) comme primitive :
//! lecture, soudure des sommets, diagnostic, puis échelle et origine. Un maillage
//! ouvert, non-variété, à faces doublées ou mal orienté par endroits est refusé :
//! les opérations booléennes ne sauraient pas le traiter.

use crate::modele::Maillage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Au-delà, l'import prévient que les opérations booléennes seront lentes.
pub const SEUIL_TRIANGLES: usize = 5000;

/// Les échelles proposées : l'OBJ d'un logiciel 3D est souvent en millimètres.
pub const ECHELLES: [f64; 4] = [1.0, 0.1, 0.01, 10.0];

/// Où mettre l'origine du maillage importé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origine {
    /// Celle du fichier.
    TelleQuelle,
    /// Le centre de sa boîte.
    Centre,
    /// Le centre du bas de sa boîte (Y le plus bas).
    Base,
}

impl Origine {
    pub const TOUTES: [Origine; 3] = [Origine::TelleQuelle, Origine::Centre, Origine::Base];

    pub fn nom(self) -> &'static str {
        match self {
            Origine::TelleQuelle => "telle quelle",
            Origine::Centre => "centre",
            Origine::Base => "base",
        }
    }

    pub fn lire(s: &str) -> Option<Origine> {
        match s {
            "telle" | "telle-quelle" | "telle quelle" => Some(Origine::TelleQuelle),
            "centre" => Some(Origine::Centre),
            "base" => Some(Origine::Base),
            _ => None,
        }
    }
}

/// Ce que l'analyse d'un fichier a trouvé.
#[derive(Clone, Debug)]
pub struct Analyse {
    pub fichier: String,
    pub echelle: f64,
    pub origine: Origine,
    /// Le rapport, ligne à ligne.
    pub lignes: Vec<String>,
    /// La raison du refus ; sinon le maillage est dans `maillage`.
    pub refus: Option<String>,
    /// Le maillage accepté (sans id : donné à l'ajout).
    pub maillage: Option<Maillage>,
}

impl Analyse {
    /// Le nom à donner à l'étape ou à la brique : le fichier sans `.obj`.
    pub fn nom(&self) -> String {
        self.fichier.strip_suffix(".obj").or(self.fichier.strip_suffix(".OBJ")).unwrap_or(&self.fichier).to_string()
    }
}

pub fn dossier(racine: &Path) -> PathBuf {
    racine.join("import")
}

/// Les fichiers OBJ du dossier d'import, par nom.
pub fn fichiers(racine: &Path) -> Vec<String> {
    // Le dossier est créé pour qu'on sache où déposer les fichiers
    let _ = std::fs::create_dir_all(dossier(racine));
    let mut l: Vec<String> = std::fs::read_dir(dossier(racine))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().ends_with(".obj"))
        .collect();
    l.sort();
    l
}

fn fr(x: f64) -> String {
    let s = format!("{x:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

fn point(p: [f64; 3]) -> String {
    format!("({}, {}, {})", fr(p[0]), fr(p[1]), fr(p[2]))
}

/// Lit, soude, diagnostique, puis met à l'échelle et place le maillage du fichier.
pub fn analyser(racine: &Path, fichier: &str, echelle: f64, origine: Origine) -> Analyse {
    let mut a = Analyse { fichier: fichier.into(), echelle, origine, lignes: Vec::new(), refus: None, maillage: None };
    match std::fs::read_to_string(dossier(racine).join(fichier)) {
        Ok(texte) => {
            if let Err(e) = examiner(&texte, &mut a) {
                a.refus = Some(e);
                a.maillage = None;
            }
        }
        Err(e) => a.refus = Some(format!("lecture impossible ({e})")),
    }
    a
}

fn examiner(texte: &str, a: &mut Analyse) -> Result<(), String> {
    // Lecture : v et f seulement (vt, vn, matériaux, groupes ignorés) ; les
    // polygones en éventail
    let mut v: Vec<[f64; 3]> = Vec::new();
    let mut polys: Vec<Vec<usize>> = Vec::new();
    for (n, l) in texte.lines().enumerate() {
        let mut m = l.split_whitespace();
        match m.next() {
            Some("v") => {
                let c: Vec<f64> = m.take(3).filter_map(|x| x.parse().ok()).collect();
                if c.len() != 3 || c.iter().any(|x| !x.is_finite()) {
                    return Err(format!("ligne {} : sommet illisible", n + 1));
                }
                v.push([c[0], c[1], c[2]]);
            }
            Some("f") => {
                let mut p = Vec::new();
                for t in m {
                    let i: i64 = t.split('/').next().and_then(|x| x.parse().ok()).ok_or(format!("ligne {} : face illisible", n + 1))?;
                    let i = if i < 0 { v.len() as i64 + i } else { i - 1 };
                    if i < 0 || i as usize >= v.len() {
                        return Err(format!("ligne {} : la face renvoie à un sommet absent", n + 1));
                    }
                    p.push(i as usize);
                }
                if p.len() >= 3 {
                    polys.push(p);
                }
            }
            _ => {}
        }
    }
    if polys.is_empty() {
        return Err("aucune face".into());
    }
    let (lo, hi) = boite(&v);
    let diag = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt();
    if diag <= 0.0 {
        return Err("maillage sans étendue".into());
    }
    let lus = v.len();
    // Soudure : les sommets à moins d'un millionième de la diagonale se confondent
    let pas = diag * 1e-6;
    let mut grille: HashMap<[i64; 3], u32> = HashMap::new();
    let mut sommets: Vec<[f64; 3]> = Vec::new();
    let nouveau: Vec<u32> = v
        .iter()
        .map(|p| {
            let k = p.map(|x| (x / pas).round() as i64);
            *grille.entry(k).or_insert_with(|| {
                sommets.push(*p);
                sommets.len() as u32 - 1
            })
        })
        .collect();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut degeneres = 0;
    for p in &polys {
        for k in 1..p.len() - 1 {
            let t = [nouveau[p[0]], nouveau[p[k]], nouveau[p[k + 1]]];
            let [x, y, z] = t.map(|i| sommets[i as usize]);
            let aire = norme(vectoriel(moins(y, x), moins(z, x)));
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] || aire <= diag * diag * 1e-12 {
                degeneres += 1;
            } else {
                triangles.push(t);
            }
        }
    }
    a.lignes.push(format!("{} triangles, {} sommets ({} lus, {} soudés)", triangles.len(), sommets.len(), lus, lus - sommets.len()));
    if degeneres > 0 {
        a.lignes.push(format!("{degeneres} triangle{} dégénéré{} retiré{}", s(degeneres), s(degeneres), s(degeneres)));
    }
    // Faces doublées
    let mut vues: HashMap<[u32; 3], usize> = HashMap::new();
    for (j, t) in triangles.iter().enumerate() {
        let mut k = *t;
        k.sort();
        if vues.insert(k, j).is_some() {
            return Err(format!("faces doublées vers {}", point(centre(&sommets, t))));
        }
    }
    // Les arêtes : chacune bordée par exactement deux triangles, parcourue une
    // fois dans chaque sens
    let mut aretes: HashMap<(u32, u32), (u32, i32)> = HashMap::new();
    for t in &triangles {
        for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let e = aretes.entry((p.min(q), p.max(q))).or_insert((0, 0));
            e.0 += 1;
            e.1 += if p < q { 1 } else { -1 };
        }
    }
    let milieu = |(p, q): (u32, u32)| {
        let (x, y) = (sommets[p as usize], sommets[q as usize]);
        point([(x[0] + y[0]) / 2.0, (x[1] + y[1]) / 2.0, (x[2] + y[2]) / 2.0])
    };
    let bords: Vec<(u32, u32)> = aretes.iter().filter(|(_, c)| c.0 == 1).map(|(k, _)| *k).collect();
    if let Some(k) = bords.first() {
        return Err(format!("maillage ouvert : {} arête{} de bord, par exemple vers {}", bords.len(), s(bords.len()), milieu(*k)));
    }
    if let Some((k, c)) = aretes.iter().find(|(_, c)| c.0 > 2) {
        return Err(format!("non-variété : une arête bordée par {} faces vers {}", c.0, milieu(*k)));
    }
    if let Some((k, _)) = aretes.iter().find(|(_, c)| c.1 != 0) {
        return Err(format!("orientation incohérente : des faces voisines retournées vers {}", milieu(*k)));
    }
    // Retourné en entier : volume négatif
    let mut vol = volume(&sommets, &triangles);
    if vol.abs() <= diag.powi(3) * 1e-12 {
        return Err("volume nul".into());
    }
    if vol < 0.0 {
        for t in &mut triangles {
            t.swap(1, 2);
        }
        vol = -vol;
        a.lignes.push("toutes les faces retournées (volume négatif)".into());
    }
    // Échelle, puis origine
    let e = a.echelle;
    let (lo, hi) = ((lo[0] * e, lo[1] * e, lo[2] * e), (hi[0] * e, hi[1] * e, hi[2] * e));
    let d = match a.origine {
        Origine::TelleQuelle => [0.0; 3],
        Origine::Centre => [(lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0, (lo.2 + hi.2) / 2.0],
        Origine::Base => [(lo.0 + hi.0) / 2.0, lo.1, (lo.2 + hi.2) / 2.0],
    };
    for p in &mut sommets {
        *p = [p[0] * e - d[0], p[1] * e - d[1], p[2] * e - d[2]];
    }
    vol *= e.powi(3);
    a.lignes.push(format!("dimensions {} × {} × {}, volume {}", fr(hi.0 - lo.0), fr(hi.1 - lo.1), fr(hi.2 - lo.2), fr(vol)));
    // Le dernier mot à Manifold, qui fera les opérations
    let faces: Vec<Vec<u32>> = triangles.iter().map(|t| t.to_vec()).collect();
    crate::booleens::volume_f64(&sommets, &faces).map_err(|x| format!("refusé par le moteur booléen ({x})"))?;
    if triangles.len() > SEUIL_TRIANGLES {
        a.lignes.push(format!("plus de {SEUIL_TRIANGLES} triangles : les opérations booléennes avec ce maillage seront lentes"));
    }
    a.maillage = Some(Maillage { id: String::new(), source: a.fichier.clone(), sommets, triangles });
    Ok(())
}

fn s(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

fn boite(v: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in v {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

fn moins(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn vectoriel(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norme(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn centre(v: &[[f64; 3]], t: &[u32; 3]) -> [f64; 3] {
    let [a, b, c] = t.map(|i| v[i as usize]);
    [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0]
}

fn volume(v: &[[f64; 3]], t: &[[u32; 3]]) -> f64 {
    t.iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| v[i as usize]);
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum::<f64>()
        / 6.0
}

/// Exporte le niveau de détail `niveau` d'une brique, tel qu'il est en cache, dans
/// le dossier d'import : `<nom>-niveau<n>.obj` (suffixé s'il existe déjà), sans
/// les lignes de cache ni de matériau. Rend le nom du fichier.
pub fn exporter(racine: &Path, b: &crate::modele::Brique, niveau: usize) -> Result<String, String> {
    let chemin = crate::lod::chemin(racine, &b.id, niveau);
    // Seul un niveau à jour, diagnostiqué et sans anomalie s'exporte
    match crate::lod::entete(&chemin, &crate::lod::empreinte(b, niveau)) {
        None => return Err(format!("le niveau {niveau} de « {} » n'est pas calculé, ou plus à jour", b.nom)),
        Some((_, None)) => return Err(format!("le niveau {niveau} de « {} » n'a pas de diagnostic", b.nom)),
        Some((_, Some(d))) if d.anomalies() > 0 => return Err(format!("le niveau {niveau} de « {} » est défectueux ({})", b.nom, d.resume())),
        Some(_) => {}
    }
    let texte = std::fs::read_to_string(&chemin).map_err(|e| format!("lecture de {} impossible ({e})", chemin.display()))?;
    let mut sortie = format!("# {} ({}), niveau de détail {niveau}, exporté par Briques\n", b.nom, b.id);
    for l in texte.lines().filter(|l| l.starts_with("v ") || l.starts_with("f ")) {
        sortie.push_str(l);
        sortie.push('\n');
    }
    let base: String = b.nom.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let base = if base.trim_matches('-').is_empty() { b.id.clone() } else { base };
    let d = dossier(racine);
    std::fs::create_dir_all(&d).map_err(|e| format!("dossier {} ({e})", d.display()))?;
    let mut nom = format!("{base}-niveau{niveau}.obj");
    let mut k = 2;
    while d.join(&nom).exists() {
        nom = format!("{base}-niveau{niveau}-{k}.obj");
        k += 1;
    }
    std::fs::write(d.join(&nom), sortie).map_err(|e| format!("écriture de {nom} impossible ({e})"))?;
    Ok(nom)
}
