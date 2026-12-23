//! Les procédures : des scripts Rhai rangés dans `Briques/procedures`, qui
//! construisent une pièce (un solide fermé) à partir de leurs paramètres.
//!
//! L'en-tête du script, en lignes `//!`, déclare son nom et ses paramètres :
//!
//! ```text
//! //! nom = Vis ISO
//! //! description = Vis métrique ISO, cotes en mm, axe Y.
//! //! echelle = 0.01
//! //! param taille : choix M2|M3|M4 = M3
//! //! param longueur : nombre 1..300 = 20 -- sous la tête
//! //! param segments : entier 6..96 = 24
//! ```
//!
//! Le script reçoit chaque paramètre en variable (un nombre, un entier, un texte),
//! et `niveau` (0 : le plus fin) ; sa dernière expression est la pièce. Elle est
//! écrite en millimètres et mise à l'échelle ensuite (`echelle`, 0,01 par défaut :
//! 1 unité de Briques = 100 mm).
//!
//! Fonctions offertes, en plus des mathématiques de Rhai (`sin`, `sqrt`, `PI()`…) :
//! `anneaux(liste, n)` et `anneaux(liste, n, cyclique)` (une suite d'anneaux
//! autour de l'axe Y : `#{y: …, r: …}`, `r` un rayon ou un tableau de `n` rayons,
//! ou `#{y: …, axe: true}` ; comme `Visserie.construire` de MeshCraft),
//! `hexagone(sur_plats, n)` (les `n` rayons d'un hexagone), `pave(x, y, z)`,
//! `cylindre(r, h, n)` (axe Y, centré), `maillage(sommets, faces)`,
//! `union(a, b)`, `soustraction(a, b)`, `intersection(a, b)`,
//! `deplacer(p, x, y, z)`, `tourner(p, ax, ay, az)` (degrés, X puis Y puis Z),
//! `echelle(p, k)`, `echelle(p, kx, ky, kz)`, `triangles(p)`, `volume(p)` ;
//! `throw "texte"` dit pourquoi la pièce est impossible.
//!
//! Un paramètre de genre `profil` (`param section : profil = pf-cercle`) désigne
//! un profil de la bibliothèque (`crate::profil`), copié dans la brique ; le
//! script le reçoit en tableau de points `[[x, y], …]`, ses courbes découpées
//! selon `niveau`, fermé sans répéter son départ et tourné dans le sens direct.
//! Pour s'en servir : `reechantillonner(profil, n)` (`n` points à égale distance
//! le long du contour, depuis son départ ; `reechantillonner(profil, n, false)`
//! pour un contour ouvert), `extruder(profil, h)` (le profil dans le plan XZ,
//! x → X et y → Z, extrudé le long de Y sur `h`, centré), `accorder(profils)`
//! (des profils fermés portés au même nombre de points, sommets gardés, et
//! recommencés là où ils se tordent le moins l'un par rapport à l'autre),
//! `melanger(a, b, t)` (deux profils accordés mêlés : 0 donne `a`, 1 donne `b`),
//! `lofter(profils, hauteurs)` (un volume qui passe d'un profil au suivant, chacun
//! à sa hauteur le long de Y, fermé par ses deux bouts ; les profils sont
//! accordés d'abord).

use crate::booleens::{self, Op, Volume};
use rhai::{Array, Dynamic, Engine, EvalAltResult, Map, Scope, FLOAT, INT};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const EXT: &str = "procedure";

/// L'échelle d'une procédure sans `echelle` dans son en-tête : 1 mm = 0,01.
pub const ECHELLE: f64 = 0.01;

/// Les échelles proposées, en base 10.
pub const ECHELLES: [f64; 5] = [0.001, 0.01, 0.1, 1.0, 10.0];

#[derive(Clone, Debug, PartialEq)]
pub enum Genre {
    Nombre(f64, f64),
    Entier(i64, i64),
    Choix(Vec<String>),
    /// L'id d'un profil (`crate::profil`).
    Profil,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parametre {
    pub nom: String,
    pub genre: Genre,
    pub defaut: String,
    pub aide: String,
    /// `si nom = a|b` à la fin de l'aide : le paramètre ne compte (et ne se
    /// montre) que si le paramètre `nom` vaut l'une de ces valeurs.
    pub si: Option<(String, Vec<String>)>,
}

/// Le paramètre `p` compte-t-il avec ces valeurs ? (Sans condition, ou si le
/// paramètre de sa condition est inconnu : oui.)
pub fn actif(p: &Parametre, valeurs: &[(String, String)]) -> bool {
    match &p.si {
        None => true,
        Some((nom, l)) => valeurs.iter().find(|x| &x.0 == nom).is_none_or(|x| l.contains(&x.1)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Procedure {
    pub id: String,
    pub nom: String,
    pub description: String,
    pub echelle: f64,
    pub parametres: Vec<Parametre>,
    pub texte: String,
    /// Les lignes d'en-tête illisibles (numéro, motif).
    pub refus: Vec<(usize, String)>,
}

fn nombre(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite())
}

/// Lit l'en-tête d'un script ; l'id est le nom du fichier.
pub fn lire(id: &str, texte: &str) -> Procedure {
    let mut p = Procedure { id: id.into(), nom: id.into(), description: String::new(), echelle: ECHELLE, parametres: Vec::new(), texte: texte.into(), refus: Vec::new() };
    for (n, l) in texte.lines().enumerate() {
        let Some(l) = l.trim_start().strip_prefix("//!") else { continue };
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        if let Some(d) = l.strip_prefix("param ") {
            match parametre(d) {
                Ok(x) => p.parametres.push(x),
                Err(e) => p.refus.push((n + 1, e)),
            }
            continue;
        }
        match l.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("nom", v)) => p.nom = v.into(),
            Some(("description", v)) => {
                if !p.description.is_empty() {
                    p.description.push(' ');
                }
                p.description += v;
            }
            Some(("echelle", v)) => match nombre(v).filter(|x| *x > 0.0) {
                Some(x) => p.echelle = x,
                None => p.refus.push((n + 1, format!("échelle illisible : {v}"))),
            },
            _ => p.refus.push((n + 1, format!("ligne d'en-tête inconnue : {l}"))),
        }
    }
    p
}

/// `longueur : nombre 1..300 = 20 -- aide`, l'aide pouvant finir par une
/// condition : `-- en mm ; si reglages = detailles` (ou `-- si …` seule).
fn parametre(d: &str) -> Result<Parametre, String> {
    let (d, aide) = d.split_once("--").map_or((d, ""), |(a, b)| (a, b.trim()));
    let (aide, si) = match aide.rfind("si ").filter(|&k| k == 0 || aide[..k].trim_end().ends_with(';')) {
        Some(k) => {
            let (n, v) = aide[k + 3..].split_once('=').ok_or("condition : si <paramètre> = <valeur>|<valeur>")?;
            let l: Vec<String> = v.split('|').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            if n.trim().is_empty() || l.is_empty() {
                return Err("condition : si <paramètre> = <valeur>|<valeur>".into());
            }
            (aide[..k].trim_end().trim_end_matches(';').trim(), Some((n.trim().to_string(), l)))
        }
        None => (aide, None),
    };
    let (nom, reste) = d.split_once(':').ok_or("paramètre sans « : »")?;
    let nom = nom.trim();
    if nom.is_empty() || !nom.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || nom.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("nom de paramètre invalide : « {nom} » (lettres, chiffres, _)"));
    }
    let (genre, defaut) = reste.split_once('=').ok_or(format!("{nom} : pas de valeur par défaut (= …)"))?;
    let defaut = defaut.trim().to_string();
    let mut mots = genre.split_whitespace();
    let bornes = |s: Option<&str>| -> Result<(f64, f64), String> {
        let (a, b) = s.and_then(|s| s.split_once("..")).ok_or(format!("{nom} : bornes attendues (min..max)"))?;
        match (nombre(a), nombre(b)) {
            (Some(a), Some(b)) if a <= b => Ok((a, b)),
            _ => Err(format!("{nom} : bornes illisibles")),
        }
    };
    let genre = match mots.next() {
        Some("nombre") => {
            let (a, b) = bornes(mots.next())?;
            Genre::Nombre(a, b)
        }
        Some("entier") => {
            let (a, b) = bornes(mots.next())?;
            Genre::Entier(a.round() as i64, b.round() as i64)
        }
        Some("choix") => {
            let l: Vec<String> = mots.collect::<Vec<_>>().join(" ").split('|').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            if l.is_empty() {
                return Err(format!("{nom} : choix vide"));
            }
            Genre::Choix(l)
        }
        Some("profil") => Genre::Profil,
        g => return Err(format!("{nom} : genre inconnu « {} » (nombre, entier, choix, profil)", g.unwrap_or(""))),
    };
    let p = Parametre { nom: nom.into(), genre, defaut, aide: aide.into(), si };
    verifier(&p, &p.defaut).map_err(|e| format!("{nom} : défaut refusé, {e}"))?;
    Ok(p)
}

/// La valeur `texte` du paramètre `p`, mise en forme ; refusée hors des bornes.
pub fn verifier(p: &Parametre, texte: &str) -> Result<String, String> {
    let t = texte.trim();
    match &p.genre {
        Genre::Nombre(a, b) => {
            let x = nombre(t).ok_or(format!("« {t} » n'est pas un nombre"))?;
            if x < *a || x > *b {
                return Err(format!("{} va de {a} à {b}", p.nom));
            }
            Ok(format!("{x}"))
        }
        Genre::Entier(a, b) => {
            let x = nombre(t).filter(|x| x.fract() == 0.0).ok_or(format!("« {t} » n'est pas un entier"))? as i64;
            if x < *a || x > *b {
                return Err(format!("{} va de {a} à {b}", p.nom));
            }
            Ok(format!("{x}"))
        }
        Genre::Choix(l) => l.iter().find(|x| x.as_str() == t).cloned().ok_or(format!("{} : {} attendu", p.nom, l.join(", "))),
        Genre::Profil => {
            if t.is_empty() || t.contains(char::is_whitespace) {
                return Err(format!("{} : l'id d'un profil attendu", p.nom));
            }
            Ok(t.to_string())
        }
    }
}

/// Les valeurs à donner au script : celles d'essai, sinon les défauts.
pub fn valeurs(p: &Procedure, essai: &HashMap<String, String>) -> Vec<(String, String)> {
    p.parametres.iter().map(|x| (x.nom.clone(), essai.get(&x.nom).filter(|v| verifier(x, v).is_ok()).cloned().unwrap_or_else(|| x.defaut.clone()))).collect()
}

/// Les profils que ces valeurs désignent (paramètres de genre `profil`).
pub fn profils_de(p: &Procedure, valeurs: &[(String, String)]) -> Vec<String> {
    p.parametres.iter().filter(|x| x.genre == Genre::Profil).filter_map(|x| valeurs.iter().find(|v| v.0 == x.nom).map(|v| v.1.clone())).collect()
}

/// Un profil reçu par le script : un tableau de points `[x, y]`.
fn points(d: &Array, quoi: &str) -> R<Vec<[f64; 2]>> {
    d.iter()
        .map(|p| -> R<[f64; 2]> {
            let a = p.read_lock::<Array>().ok_or(format!("{quoi} : point [x, y] attendu"))?;
            match a.as_slice() {
                [x, y] => Ok([num(x)?, num(y)?]),
                _ => Err(format!("{quoi} : point [x, y] attendu").into()),
            }
        })
        .collect()
}

fn tableau(l: &[[f64; 2]]) -> Array {
    l.iter().map(|p| Dynamic::from_array(vec![Dynamic::from_float(p[0]), Dynamic::from_float(p[1])])).collect()
}

/// Le profil `l` (fermé, sens direct) dans le plan XZ, extrudé le long de Y.
fn extruder(l: &[[f64; 2]], h: f64) -> R<Piece> {
    if l.len() < 3 {
        return Err("extruder : un profil fermé d'au moins trois points".into());
    }
    if h <= 0.0 {
        return Err("extruder : une hauteur positive".into());
    }
    let mut l = l.to_vec();
    if crate::profil::aire(&l) < 0.0 {
        l.reverse();
    }
    let tris = crate::profil::trianguler(&l);
    if tris.len() != l.len() - 2 {
        return Err("extruder : le profil n'est pas un contour simple (il se croise ?)".into());
    }
    let n = l.len();
    let mut sommets: Vec<[f64; 3]> = Vec::with_capacity(2 * n);
    for y in [-h / 2.0, h / 2.0] {
        sommets.extend(l.iter().map(|p| [p[0], y, p[1]]));
    }
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for k in 0..n {
        let j = (k + 1) % n;
        faces.push(vec![k as u32, j as u32, (n + j) as u32, (n + k) as u32]);
    }
    for t in tris {
        faces.push(vec![(n + t[0]) as u32, (n + t[1]) as u32, (n + t[2]) as u32]);
        faces.push(vec![t[2] as u32, t[1] as u32, t[0] as u32]);
    }
    piece(&sommets, faces, "extruder")
}

/// Un tableau de profils reçu par le script.
fn profils(d: &Array, quoi: &str) -> R<Vec<Vec<[f64; 2]>>> {
    d.iter()
        .enumerate()
        .map(|(i, p)| {
            let a = p.read_lock::<Array>().ok_or(format!("{quoi} : le profil {i} n'est pas un tableau de points"))?;
            points(&a, quoi)
        })
        .collect()
}

/// Des profils reliés d'une hauteur à la suivante le long de Y (hauteurs
/// croissantes), fermé par le premier et le dernier.
fn lofter(l: &[Vec<[f64; 2]>], hauteurs: &[f64]) -> R<Piece> {
    if l.len() < 2 || l.len() != hauteurs.len() {
        return Err(format!("lofter : au moins deux profils, et une hauteur par profil ({} profils, {} hauteurs)", l.len(), hauteurs.len()).into());
    }
    if hauteurs.windows(2).any(|w| w[1] <= w[0]) {
        return Err("lofter : les hauteurs doivent croître".into());
    }
    let l = crate::profil::accorder(l).map_err(|e| format!("lofter : {e}"))?;
    let n = l[0].len();
    let (bas, haut) = (crate::profil::trianguler(&l[0]), crate::profil::trianguler(&l[l.len() - 1]));
    if bas.len() != n - 2 || haut.len() != n - 2 {
        return Err("lofter : le premier ou le dernier profil n'est pas un contour simple (il se croise ?)".into());
    }
    let mut sommets: Vec<[f64; 3]> = Vec::with_capacity(l.len() * n);
    for (p, y) in l.iter().zip(hauteurs) {
        sommets.extend(p.iter().map(|q| [q[0], *y, q[1]]));
    }
    let s = |anneau: usize, k: usize| (anneau * n + k % n) as u32;
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for i in 0..l.len() - 1 {
        for k in 0..n {
            let (a0, a1, b0, b1) = (s(i, k), s(i, k + 1), s(i + 1, k), s(i + 1, k + 1));
            faces.push(vec![a0, a1, b1]);
            faces.push(vec![a0, b1, b0]);
        }
    }
    let der = l.len() - 1;
    for t in haut {
        faces.push(vec![s(der, t[0]), s(der, t[1]), s(der, t[2])]);
    }
    for t in bas {
        faces.push(vec![s(0, t[2]), s(0, t[1]), s(0, t[0])]);
    }
    piece(&sommets, faces, "lofter")
}

/// Une pièce construite par un script.
#[derive(Clone)]
pub struct Piece(pub Volume);

type R<T> = Result<T, Box<EvalAltResult>>;

fn num(d: &Dynamic) -> R<f64> {
    if let Ok(x) = d.as_float() {
        Ok(x)
    } else if let Ok(i) = d.as_int() {
        Ok(i as f64)
    } else {
        Err(format!("nombre attendu, pas {}", d.type_name()).into())
    }
}

fn entier(d: &Dynamic) -> R<usize> {
    let x = num(d)?;
    if x < 0.0 || x.fract() != 0.0 {
        return Err(format!("entier positif attendu, pas {x}").into());
    }
    Ok(x as usize)
}

/// Le volume d'une pièce (positif si elle est bien orientée).
pub fn mesure(v: &Volume) -> f64 {
    let (ps, tris) = booleens::triangles(v);
    let mut s = 0.0;
    for t in tris {
        let [a, b, c] = t.map(|i| ps[i]);
        s += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    s / 6.0
}

/// Un solide de polygones (sens direct vu de dehors, retourné s'il ne l'est pas)
/// en pièce.
fn piece(sommets: &[[f64; 3]], mut faces: Vec<Vec<u32>>, quoi: &str) -> R<Piece> {
    let mut v = 0.0;
    for p in &faces {
        for i in 1..p.len().saturating_sub(1) {
            let [a, b, c] = [p[0], p[i], p[i + 1]].map(|k| sommets[k as usize]);
            v += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
    }
    if v < 0.0 {
        for f in &mut faces {
            f.reverse();
        }
    }
    booleens::volume_f64(sommets, &faces).map(Piece).map_err(|e| format!("{quoi} : {e}").into())
}

/// `Visserie.construire` de MeshCraft : des anneaux de `n` sommets autour de Y.
fn anneaux(liste: Array, n: INT, cyclique: bool) -> R<Piece> {
    let n = usize::try_from(n).ok().filter(|n| *n >= 3).ok_or("anneaux : au moins 3 sommets par anneau")?;
    let mut sommets: Vec<[f64; 3]> = Vec::new();
    // Chaque anneau : son premier sommet, et s'il est sur l'axe
    let mut debuts: Vec<(usize, bool)> = Vec::new();
    for (i, a) in liste.iter().enumerate() {
        let m = a.read_lock::<Map>().ok_or(format!("anneau {i} : #{{y: …, r: …}} attendu"))?;
        let y = num(m.get("y").ok_or(format!("anneau {i} sans y"))?)?;
        if m.get("axe").is_some_and(|x| x.as_bool().unwrap_or(false)) {
            debuts.push((sommets.len(), true));
            sommets.push([0.0, y, 0.0]);
            continue;
        }
        let r = m.get("r").ok_or(format!("anneau {i} sans r ni axe"))?;
        let rayons: Vec<f64> = match r.read_lock::<Array>() {
            Some(l) if l.len() == n => l.iter().map(num).collect::<R<_>>()?,
            Some(l) => return Err(format!("anneau {i} : {} rayons pour {n} sommets", l.len()).into()),
            None => vec![num(r)?; n],
        };
        debuts.push((sommets.len(), false));
        for (k, r) in rayons.into_iter().enumerate() {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            sommets.push([r * t.cos(), y, r * t.sin()]);
        }
    }
    let m = debuts.len();
    if m < 2 {
        return Err("anneaux : deux anneaux au moins".into());
    }
    let idx = |(d, axe): (usize, bool), k: usize| if axe { d as u32 } else { (d + k % n) as u32 };
    let mut faces = Vec::new();
    for i in 0..if cyclique { m } else { m - 1 } {
        let (a, b) = (debuts[i], debuts[(i + 1) % m]);
        for k in 0..n {
            let q = [idx(a, k), idx(b, k), idx(b, k + 1), idx(a, k + 1)];
            let f: Vec<u32> = (0..4).filter(|j| q[*j] != q[(j + 1) % 4]).map(|j| q[j]).collect();
            if f.len() >= 3 {
                faces.push(f);
            }
        }
    }
    piece(&sommets, faces, "anneaux")
}

fn transformer(p: &Piece, f: impl Fn([f64; 3]) -> [f64; 3], miroir: bool) -> R<Piece> {
    booleens::transformer(&p.0, f, miroir).map(Piece).map_err(|e| e.into())
}

fn combiner(a: Piece, b: Piece, op: Op, quoi: &str) -> R<Piece> {
    match booleens::combiner(&a.0, &b.0, op) {
        Ok(Some(v)) => Ok(Piece(v)),
        Ok(None) => Err(format!("{quoi} : rien ne reste").into()),
        Err(e) => Err(format!("{quoi} : {e}").into()),
    }
}

fn tourner(p: Piece, a: [f64; 3]) -> R<Piece> {
    let [(sx, cx), (sy, cy), (sz, cz)] = a.map(|d| d.to_radians().sin_cos());
    transformer(
        &p,
        |q| {
            let [x, y, z] = q;
            let (y, z) = (y * cx - z * sx, y * sx + z * cx);
            let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
            [x * cz - y * sz, x * sz + y * cz, z]
        },
        false,
    )
}

fn echelle(p: Piece, k: [f64; 3]) -> R<Piece> {
    if k.iter().any(|x| *x == 0.0) {
        return Err("échelle nulle".into());
    }
    transformer(&p, |q| [q[0] * k[0], q[1] * k[1], q[2] * k[2]], k[0] * k[1] * k[2] < 0.0)
}

/// Le moteur Rhai et les fonctions géométriques ; `arret` l'interrompt.
fn moteur(arret: Option<Arc<AtomicBool>>) -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(200_000_000);
    e.on_progress(move |_| arret.as_ref().filter(|a| a.load(Ordering::Relaxed)).map(|_| Dynamic::from("arrêté".to_string())));
    e.register_type_with_name::<Piece>("Piece");
    e.register_fn("anneaux", |l: Array, n: INT| anneaux(l, n, false));
    e.register_fn("anneaux", |l: Array, n: INT, c: bool| anneaux(l, n, c));
    e.register_fn("hexagone", |s: Dynamic, n: INT| -> R<Array> {
        let s = num(&s)?;
        let n = n.max(3) as usize;
        let tiers = std::f64::consts::PI / 3.0;
        Ok((0..n)
            .map(|k| {
                let t = std::f64::consts::TAU * k as f64 / n as f64;
                Dynamic::from_float(s / 2.0 / (((t % tiers) + tiers) % tiers - tiers / 2.0).cos())
            })
            .collect())
    });
    e.register_fn("pave", |x: Dynamic, y: Dynamic, z: Dynamic| -> R<Piece> {
        let s = crate::csg::pave(num(&x)?, num(&y)?, num(&z)?);
        piece(&s.sommets, s.faces, "pave")
    });
    e.register_fn("cylindre", |r: Dynamic, h: Dynamic, n: INT| -> R<Piece> {
        let (r, h) = (num(&r)?, num(&h)?);
        let mut l = Array::new();
        for (y, axe) in [(-h / 2.0, true), (-h / 2.0, false), (h / 2.0, false), (h / 2.0, true)] {
            let mut m = Map::new();
            m.insert("y".into(), Dynamic::from_float(y));
            if axe {
                m.insert("axe".into(), Dynamic::TRUE);
            } else {
                m.insert("r".into(), Dynamic::from_float(r));
            }
            l.push(Dynamic::from_map(m));
        }
        anneaux(l, n, false)
    });
    e.register_fn("maillage", |s: Array, f: Array| -> R<Piece> {
        let sommets: Vec<[f64; 3]> = s
            .iter()
            .map(|p| -> R<[f64; 3]> {
                let a = p.read_lock::<Array>().ok_or("sommet : [x, y, z] attendu")?;
                match a.as_slice() {
                    [x, y, z] => Ok([num(x)?, num(y)?, num(z)?]),
                    _ => Err("sommet : [x, y, z] attendu".into()),
                }
            })
            .collect::<R<_>>()?;
        let faces: Vec<Vec<u32>> = f
            .iter()
            .map(|p| -> R<Vec<u32>> {
                let a = p.read_lock::<Array>().ok_or("face : tableau d'indices attendu")?;
                a.iter().map(|i| entier(i).and_then(|i| if i < sommets.len() { Ok(i as u32) } else { Err(format!("face : indice {i} hors des sommets").into()) })).collect()
            })
            .collect::<R<_>>()?;
        piece(&sommets, faces, "maillage")
    });
    e.register_fn("union", |a: Piece, b: Piece| combiner(a, b, Op::Union, "union"));
    e.register_fn("soustraction", |a: Piece, b: Piece| combiner(a, b, Op::Difference, "soustraction"));
    e.register_fn("intersection", |a: Piece, b: Piece| combiner(a, b, Op::Intersection, "intersection"));
    e.register_fn("deplacer", |p: Piece, x: Dynamic, y: Dynamic, z: Dynamic| -> R<Piece> {
        let d = [num(&x)?, num(&y)?, num(&z)?];
        transformer(&p, |q| [q[0] + d[0], q[1] + d[1], q[2] + d[2]], false)
    });
    e.register_fn("tourner", |p: Piece, x: Dynamic, y: Dynamic, z: Dynamic| -> R<Piece> { tourner(p, [num(&x)?, num(&y)?, num(&z)?]) });
    e.register_fn("echelle", |p: Piece, k: Dynamic| -> R<Piece> {
        let k = num(&k)?;
        echelle(p, [k; 3])
    });
    e.register_fn("echelle", |p: Piece, x: Dynamic, y: Dynamic, z: Dynamic| -> R<Piece> { echelle(p, [num(&x)?, num(&y)?, num(&z)?]) });
    e.register_fn("reechantillonner", |l: Array, n: INT| -> R<Array> { Ok(tableau(&crate::profil::reechantillonner(&points(&l, "reechantillonner")?, n.max(0) as usize, true))) });
    e.register_fn("reechantillonner", |l: Array, n: INT, ferme: bool| -> R<Array> { Ok(tableau(&crate::profil::reechantillonner(&points(&l, "reechantillonner")?, n.max(0) as usize, ferme))) });
    e.register_fn("extruder", |l: Array, h: Dynamic| -> R<Piece> { extruder(&points(&l, "extruder")?, num(&h)?) });
    e.register_fn("accorder", |l: Array| -> R<Array> {
        let r = crate::profil::accorder(&profils(&l, "accorder")?).map_err(|e| format!("accorder : {e}"))?;
        Ok(r.iter().map(|p| Dynamic::from_array(tableau(p))).collect())
    });
    e.register_fn("melanger", |a: Array, b: Array, t: Dynamic| -> R<Array> {
        let (a, b, t) = (points(&a, "melanger")?, points(&b, "melanger")?, num(&t)?);
        if a.len() != b.len() {
            return Err(format!("melanger : {} points contre {} (accorder les profils d'abord)", a.len(), b.len()).into());
        }
        Ok(tableau(&a.iter().zip(&b).map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]).collect::<Vec<_>>()))
    });
    e.register_fn("lofter", |l: Array, h: Array| -> R<Piece> {
        let hauteurs: Vec<f64> = h.iter().map(num).collect::<R<_>>()?;
        lofter(&profils(&l, "lofter")?, &hauteurs)
    });
    e.register_fn("triangles", |p: &mut Piece| -> INT { (p.0.hs.len() / 3) as INT });
    e.register_fn("volume", |p: &mut Piece| -> FLOAT { mesure(&p.0) });
    e
}

/// Le message d'une erreur du script : celle levée dans une fonction du script
/// (`throw` compris) plutôt que l'appel qui l'enveloppe.
fn message(x: &EvalAltResult) -> String {
    match x {
        EvalAltResult::ErrorInFunctionCall(_, _, dedans, _) => message(dedans),
        EvalAltResult::ErrorTerminated(..) => "arrêté".to_string(),
        EvalAltResult::ErrorTooManyOperations(..) => "trop d'opérations : une boucle sans fin ?".to_string(),
        EvalAltResult::ErrorRuntime(v, pos) if !pos.is_none() => format!("{} (ligne {})", v, pos.line().unwrap_or(0)),
        x => x.to_string(),
    }
}

/// Le résultat d'une procédure : sa pièce à l'échelle.
pub struct Resultat {
    pub volume: Volume,
    pub triangles: usize,
}

/// Exécute la procédure avec ces valeurs d'essai (les défauts pour les autres), à
/// l'échelle `k`, au niveau de détail `niveau`, ses paramètres `profil` pris dans
/// `profils`. Une erreur du script dit sa ligne.
pub fn executer(p: &Procedure, essai: &HashMap<String, String>, k: f64, niveau: usize, profils: &[Arc<crate::profil::Profil>], arret: Option<Arc<AtomicBool>>) -> Result<Resultat, String> {
    let e = moteur(arret);
    let mut scope = Scope::new();
    for (x, (nom, v)) in p.parametres.iter().zip(valeurs(p, essai)) {
        match x.genre {
            Genre::Nombre(..) => scope.push(nom, nombre(&v).unwrap_or(0.0)),
            Genre::Entier(..) => scope.push(nom, nombre(&v).unwrap_or(0.0) as INT),
            Genre::Choix(_) => scope.push(nom, v),
            Genre::Profil => {
                let pr = profils.iter().find(|q| q.id == v).ok_or(format!("{nom} : profil {v} absent"))?;
                if let Some(d) = pr.defaut() {
                    return Err(format!("{nom} : profil « {} » inutilisable, {d}", pr.nom));
                }
                scope.push(nom, tableau(&pr.points(niveau)))
            }
        };
    }
    scope.push("niveau", niveau as INT);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.eval_with_scope::<Dynamic>(&mut scope, &p.texte)))
        .map_err(|_| "le script a fait échouer le calcul".to_string())?
        .map_err(|x| message(&x))?;
    let t = r.type_name().to_string();
    let piece = r.try_cast::<Piece>().ok_or(format!("le script doit finir par une pièce, pas {t}"))?;
    let v = if (k - 1.0).abs() < 1e-12 { piece.0 } else { echelle(piece, [k; 3]).map_err(|e| e.to_string())?.0 };
    let triangles = v.hs.len() / 3;
    Ok(Resultat { volume: v, triangles })
}
