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
//! selon `niveau` (3.20 : selon une tolérance, voir `Profil::tolerance`), fermé sans répéter son départ et tourné dans le sens direct.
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
//!
//! Un paramètre de genre `reseau` (`param chemin : reseau = rs-coude`) désigne
//! un réseau de la bibliothèque (`crate::reseau`), copié dans la brique ; le
//! script le reçoit en `#{nom, sommets: [#{nom, x, y, z, cintrage, lisse}, …],
//! aretes: [[a, b], …]}` (les arêtes par rangs de sommets, ou par noms).
//! `tubulure(reseau, exterieur)`, `tubulure(reseau, exterieur, interieur)`,
//! `tubulure(reseau, exterieur, interieur, segments)` y balaie un profil (voir
//! `crate::tubulure` : coudes cintrés ou lisses, passages et piquages aux nœuds,
//! rotules) ;
//! `interieur` vide (`[]`) : pleine ; `segments` : d'un quart de tour (8 par
//! défaut). `balayer(profil, chemin)`, `balayer(profil, chemin, rayon)`,
//! `balayer(profil, chemin, rayon, segments)` balaie un profil le long d'un
//! chemin de points `[[x, y, z], …]`, ses coudes cintrés au rayon donné (0 :
//! onglets vifs) ; un chemin qui revient à son premier point fait une boucle.
//! Le réseau reçu porte aussi ses sections (6.50) : `sections: [#{position,
//! profil, echelle, rotation, points}, …]`. `balayage(reseau, section, epaisseur)`,
//! `balayage(reseau, section, epaisseur, segments)`,
//! `balayage(reseau, section, epaisseur, raccord, segments)`,
//! `balayage(reseau, section, epaisseur, raccord, rotation, segments)` balaie la
//! section le long d'un réseau sans nœud en passant par ses sections (voir
//! `crate::tubulure::balayage`) ; `epaisseur` > 0 : creux ; `raccord` :
//! « lisse » (par défaut) ou « droit » ; `rotation` : celle de la section de
//! base autour du chemin, en degrés (les sections ont la leur, `rotation`).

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
    /// L'id d'un réseau (`crate::reseau`).
    Reseau,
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
/// Deux scripts pareils ligne à ligne (2.10.2) : une brique relit le sien sans
/// le retour à la ligne final que le fichier de la bibliothèque garde.
pub fn meme_texte(a: &str, b: &str) -> bool {
    a.lines().eq(b.lines())
}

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
        Some("reseau") => Genre::Reseau,
        g => return Err(format!("{nom} : genre inconnu « {} » (nombre, entier, choix, profil, reseau)", g.unwrap_or(""))),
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
        Genre::Profil | Genre::Reseau => {
            if t.is_empty() || t.contains(char::is_whitespace) {
                return Err(format!("{} : l'id d'un {} attendu", p.nom, if p.genre == Genre::Profil { "profil" } else { "réseau" }));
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

/// Les réseaux que ces valeurs désignent (paramètres de genre `reseau`).
pub fn reseaux_de(p: &Procedure, valeurs: &[(String, String)]) -> Vec<String> {
    p.parametres.iter().filter(|x| x.genre == Genre::Reseau).filter_map(|x| valeurs.iter().find(|v| v.0 == x.nom).map(|v| v.1.clone())).collect()
}

/// Un réseau donné au script.
fn carte_reseau(r: &crate::reseau::Reseau) -> Map {
    let mut m = Map::new();
    m.insert("nom".into(), Dynamic::from(r.nom.clone()));
    let sommets: Array = r
        .sommets
        .iter()
        .map(|s| {
            let mut x = Map::new();
            x.insert("nom".into(), Dynamic::from(s.nom.clone()));
            x.insert("x".into(), Dynamic::from_float(s.p[0]));
            x.insert("y".into(), Dynamic::from_float(s.p[1]));
            x.insert("z".into(), Dynamic::from_float(s.p[2]));
            x.insert("cintrage".into(), Dynamic::from_float(s.cintrage));
            x.insert("lisse".into(), Dynamic::from_bool(s.lisse));
            Dynamic::from_map(x)
        })
        .collect();
    let aretes: Array = r.aretes.iter().map(|e| Dynamic::from_array(vec![Dynamic::from_int(e.a as INT), Dynamic::from_int(e.b as INT)])).collect();
    m.insert("sommets".into(), Dynamic::from_array(sommets));
    m.insert("aretes".into(), Dynamic::from_array(aretes));
    m
}

/// Un réseau rendu par le script (voir `carte_reseau`).
fn reseau_de(m: &Map) -> R<crate::reseau::Reseau> {
    let mut r = crate::reseau::Reseau::vide("script", m.get("nom").and_then(|x| x.clone().into_string().ok()).as_deref().unwrap_or("réseau"));
    let sommets = m.get("sommets").and_then(|x| x.read_lock::<Array>().map(|a| a.clone())).ok_or("réseau : sommets: [#{x, y, z}, …] attendu")?;
    for (k, s) in sommets.iter().enumerate() {
        let x = s.read_lock::<Map>().ok_or(format!("réseau : le sommet {k} n'est pas #{{x, y, z}}"))?;
        let c = |n: &str| -> R<f64> { num(x.get(n).ok_or(format!("réseau : le sommet {k} n'a pas de {n}"))?) };
        let i = r.ajouter([0.0; 3]);
        r.sommets[i].p = [c("x")?, c("y")?, c("z")?];
        r.sommets[i].cintrage = match x.get("cintrage") {
            Some(v) => num(v)?,
            None => 0.0,
        };
        if let Some(nom) = x.get("nom").and_then(|v| v.clone().into_string().ok()) {
            r.sommets[i].nom = nom;
        }
        if let Some(l) = x.get("lisse").and_then(|v| v.as_bool().ok()) {
            r.sommets[i].lisse = l;
        }
    }
    let aretes = m.get("aretes").and_then(|x| x.read_lock::<Array>().map(|a| a.clone())).ok_or("réseau : aretes: [[a, b], …] attendu")?;
    for (k, e) in aretes.iter().enumerate() {
        let a = e.read_lock::<Array>().ok_or(format!("réseau : l'arête {k} n'est pas [a, b]"))?;
        let bout = |d: &Dynamic| -> R<usize> {
            if let Ok(n) = d.clone().into_string() {
                return r.sommet(&n).ok_or(format!("réseau : pas de sommet {n}").into());
            }
            entier(d)
        };
        match a.as_slice() {
            [x, y] => {
                let (x, y) = (bout(x)?, bout(y)?);
                r.relier(x, y)?;
            }
            _ => return Err(format!("réseau : l'arête {k} n'est pas [a, b]").into()),
        }
    }
    Ok(r)
}

/// Les mailles d'une tubulure en pièce : l'union des extérieures, moins celle
/// des intérieures.
fn assembler(plan: crate::tubulure::Plan, quoi: &str) -> R<Piece> {
    let mut ext = plan.exterieur.into_iter().map(|m| piece(&m.sommets, m.faces, quoi));
    let mut tout = ext.next().ok_or(format!("{quoi} : rien à balayer"))??;
    for p in ext {
        tout = combiner(tout, p?, Op::Union, quoi)?;
    }
    let mut int = plan.interieur.into_iter().map(|m| piece(&m.sommets, m.faces, quoi));
    if let Some(c) = int.next() {
        let mut creux = c?;
        for p in int {
            creux = combiner(creux, p?, Op::Union, quoi)?;
        }
        tout = combiner(tout, creux, Op::Difference, quoi)?;
    }
    Ok(tout)
}

fn tuber(r: &Map, ext: &Array, int: &Array, seg: INT) -> R<Piece> {
    let r = reseau_de(r)?;
    // Un profil percé (2.90.2) : ses contours, la matière et un trou, qui
    // fait l'intérieur
    let (ext, int) = if est_contours(ext) {
        let c = contours(ext, "tubulure")?;
        let (matiere, trous): (Vec<_>, Vec<_>) = c.into_iter().partition(|l| crate::profil::aire(l) > 0.0);
        if matiere.len() != 1 || trous.len() > 1 {
            return Err(format!("tubulure : un contour et au plus un trou ({} et {})", nb_contours(matiere.len()), match trous.len() {
                0 | 1 => format!("{} trou", trous.len()),
                n => format!("{n} trous"),
            })
            .into());
        }
        if !int.is_empty() && !trous.is_empty() {
            return Err("tubulure : le profil extérieur est déjà percé, l'intérieur est de trop".into());
        }
        let mut matiere = matiere;
        let ext = matiere.remove(0);
        let int = match trous.into_iter().next() {
            // Le trou, remis dans le sens direct comme un profil
            Some(mut t) => {
                t[1..].reverse();
                t
            }
            None => points(int, "tubulure")?,
        };
        (ext, int)
    } else {
        (points(ext, "tubulure")?, points(int, "tubulure")?)
    };
    let plan = crate::tubulure::tubulure(&r, &ext, (!int.is_empty()).then_some(int.as_slice()), seg.max(1) as usize).map_err(|e| format!("tubulure : {e}"))?;
    assembler(plan, "tubulure")
}

/// Le balayage à sections (6.50) : le réseau `rm` (une seule chaîne) et ses
/// sections, la section `base` aux bouts ; `epaisseur` > 0 : creux.
fn balayer_sections(rm: &Map, base: &Array, epaisseur: f64, raccord: &str, rotation: f64, seg: INT) -> R<Piece> {
    let raccord = match raccord {
        "lisse" => crate::tubulure::Raccord::Lisse,
        "droit" => crate::tubulure::Raccord::Droit,
        x => return Err(format!("balayage : raccord « {x} » inconnu (lisse ou droit)").into()),
    };
    let r = reseau_de(rm)?;
    let base = points(base, "balayage")?;
    let mut stations: Vec<crate::tubulure::Station> = Vec::new();
    if let Some(a) = rm.get("sections").and_then(|x| x.read_lock::<Array>().map(|a| a.clone())) {
        for (k, s) in a.iter().enumerate() {
            let m = s.read_lock::<Map>().ok_or(format!("balayage : la section {k} n'est pas #{{position, echelle, points}}"))?;
            let position = num(m.get("position").ok_or(format!("balayage : la section {k} n'a pas de position"))?)?;
            let echelle = match m.get("echelle") {
                Some(e) => num(e)?,
                None => 1.0,
            };
            let pts = m.get("points").and_then(|x| x.read_lock::<Array>().map(|a| a.clone())).ok_or(format!("balayage : la section {k} n'a pas de points"))?;
            let pts = points(&pts, "balayage")?;
            let angle = match m.get("rotation") {
                Some(a) => num(a)?,
                None => 0.0,
            };
            stations.push(((position / 100.0).clamp(0.0, 1.0), pts.iter().map(|p| [p[0] * echelle, p[1] * echelle]).collect(), angle));
        }
    }
    let plan = crate::tubulure::balayage(&r, &base, rotation, &stations, epaisseur.max(0.0), raccord, seg.max(1) as usize).map_err(|e| format!("balayage : {e}"))?;
    assembler(plan, "balayage")
}

fn balayer(profil: &Array, chemin: &Array, rayon: f64, seg: INT) -> R<Piece> {
    let l = points(profil, "balayer")?;
    let c: Vec<[f64; 3]> = chemin
        .iter()
        .map(|p| -> R<[f64; 3]> {
            let a = p.read_lock::<Array>().ok_or("balayer : point [x, y, z] attendu")?;
            match a.as_slice() {
                [x, y, z] => Ok([num(x)?, num(y)?, num(z)?]),
                _ => Err("balayer : point [x, y, z] attendu".into()),
            }
        })
        .collect::<R<_>>()?;
    let r = crate::tubulure::chemin(&c, rayon).map_err(|e| format!("balayer : {e}"))?;
    let plan = crate::tubulure::tubulure(&r, &l, None, seg.max(1) as usize).map_err(|e| format!("balayer : {e}"))?;
    assembler(plan, "balayer")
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

/// Un tableau reçu par le script est-il une liste de contours (2.90) plutôt
/// qu'une liste de points ? Son premier élément est alors lui-même un
/// tableau de points.
fn est_contours(d: &Array) -> bool {
    d.first().and_then(|x| x.read_lock::<Array>()).and_then(|a| a.first().map(|y| y.is::<Array>())).unwrap_or(false)
}

/// Des contours fermés reçus par le script (2.90) : sans leur point de
/// fermeture répété, puis orientés par la règle pair-impair.
fn contours(d: &Array, quoi: &str) -> R<Vec<Vec<[f64; 2]>>> {
    let mut l = Vec::with_capacity(d.len());
    for (i, c) in d.iter().enumerate() {
        let a = c.read_lock::<Array>().ok_or(format!("{quoi} : le contour {} n'est pas un tableau de points", i + 1))?;
        let mut p = points(&a, quoi)?;
        p.dedup_by(|b, a| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9);
        while p.len() > 1 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) < 1e-9 {
            p.pop();
        }
        if p.len() < 3 {
            return Err(format!("{quoi} : le contour {} a moins de trois points", i + 1).into());
        }
        l.push(p);
    }
    if l.is_empty() {
        return Err(format!("{quoi} : aucun contour").into());
    }
    Ok(crate::profil::orienter(l))
}

/// Les triangles d'une face percée (2.90), en rangs dans les contours mis
/// bout à bout ; refusés si leur aire ne fait pas celle de la matière (des
/// contours qui se croisent ou se coupent).
fn couvercle(c: &[Vec<[f64; 2]>], quoi: &str) -> R<Vec<[usize; 3]>> {
    let mut rang = HashMap::new();
    let mut o = 0;
    for l in c {
        for (k, p) in l.iter().enumerate() {
            rang.entry((p[0].to_bits(), p[1].to_bits())).or_insert(o + k);
        }
        o += l.len();
    }
    let (pts, tris) = crate::profil::trianguler_avec_trous(c);
    let attendue: f64 = c.iter().map(|l| crate::profil::aire(l)).sum();
    let faite: f64 = tris.iter().map(|t| crate::profil::aire(&[pts[t[0]], pts[t[1]], pts[t[2]]])).sum();
    if attendue <= 0.0 || (faite - attendue).abs() > 1e-6 * attendue.max(1.0) {
        return Err(format!("{quoi} : les contours se croisent ou se coupent").into());
    }
    tris.iter()
        .map(|t| -> R<[usize; 3]> {
            let r = |i: usize| rang.get(&(pts[i][0].to_bits(), pts[i][1].to_bits())).copied().ok_or_else(|| Box::<EvalAltResult>::from(format!("{quoi} : point perdu")));
            Ok([r(t[0])?, r(t[1])?, r(t[2])?])
        })
        .collect()
}

/// Des contours (2.90) extrudés comme un profil : les faces avant et arrière
/// percées, une paroi le long de chaque contour.
fn extruder_contours(c: &[Vec<[f64; 2]>], h: f64) -> R<Piece> {
    if c.len() == 1 {
        return extruder(&c[0], h);
    }
    if h <= 0.0 {
        return Err("extruder : une hauteur positive".into());
    }
    let tris = couvercle(c, "extruder")?;
    let n: usize = c.iter().map(Vec::len).sum();
    let mut sommets: Vec<[f64; 3]> = Vec::with_capacity(2 * n);
    for y in [-h / 2.0, h / 2.0] {
        for l in c {
            sommets.extend(l.iter().map(|p| [p[0], y, p[1]]));
        }
    }
    let mut faces: Vec<Vec<u32>> = Vec::new();
    let mut o = 0;
    for l in c {
        let m = l.len();
        for k in 0..m {
            let (a, b) = (o + k, o + (k + 1) % m);
            faces.push(vec![a as u32, b as u32, (n + b) as u32, (n + a) as u32]);
        }
        o += m;
    }
    for t in tris {
        faces.push(vec![(n + t[0]) as u32, (n + t[1]) as u32, (n + t[2]) as u32]);
        faces.push(vec![t[2] as u32, t[1] as u32, t[0] as u32]);
    }
    piece(&sommets, faces, "extruder")
}

/// Des profils à plusieurs contours (2.90) accordés contour par contour :
/// chacun porte le même nombre de contours ; les trous (ceux du premier
/// profil) gardent leur sens inverse.
fn accorder_contours(l: &[Vec<Vec<[f64; 2]>>], quoi: &str) -> R<Vec<Vec<Vec<[f64; 2]>>>> {
    let nc = l[0].len();
    if let Some(i) = l.iter().position(|p| p.len() != nc) {
        return Err(format!("{quoi} : le profil {} a {}, le premier en a {nc}", i + 1, nb_contours(l[i].len())).into());
    }
    let mut r: Vec<Vec<Vec<[f64; 2]>>> = vec![Vec::with_capacity(nc); l.len()];
    for c in 0..nc {
        let trou = crate::profil::aire(&l[0][c]) < 0.0;
        let a = crate::profil::accorder(&l.iter().map(|p| p[c].clone()).collect::<Vec<_>>()).map_err(|e| format!("{quoi} : contour {} : {e}", c + 1))?;
        for (i, mut anneau) in a.into_iter().enumerate() {
            if trou {
                anneau[1..].reverse();
            }
            r[i].push(anneau);
        }
    }
    Ok(r)
}

/// « 1 contour », « 2 contours » (2.90.1).
fn nb_contours(n: usize) -> String {
    format!("{n} contour{}", if n > 1 { "s" } else { "" })
}

/// Des profils à plusieurs contours reliés d'une hauteur à la suivante (2.90).
fn lofter_contours(l: &[Vec<Vec<[f64; 2]>>], hauteurs: &[f64]) -> R<Piece> {
    if l.len() < 2 || l.len() != hauteurs.len() {
        return Err(format!("lofter : au moins deux profils, et une hauteur par profil ({} profils, {} hauteurs)", l.len(), hauteurs.len()).into());
    }
    if hauteurs.windows(2).any(|w| w[1] <= w[0]) {
        return Err("lofter : les hauteurs doivent croître".into());
    }
    if l.iter().all(|p| p.len() == 1) {
        return lofter(&l.iter().map(|p| p[0].clone()).collect::<Vec<_>>(), hauteurs);
    }
    let l = accorder_contours(l, "lofter")?;
    let der = l.len() - 1;
    let (bas, haut) = (couvercle(&l[0], "lofter")?, couvercle(&l[der], "lofter")?);
    let n: usize = l[0].iter().map(Vec::len).sum();
    let mut sommets: Vec<[f64; 3]> = Vec::with_capacity(l.len() * n);
    for (p, y) in l.iter().zip(hauteurs) {
        for c in p {
            sommets.extend(c.iter().map(|q| [q[0], *y, q[1]]));
        }
    }
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for i in 0..der {
        let mut o = 0;
        for c in &l[0] {
            let m = c.len();
            let s = |anneau: usize, k: usize| (anneau * n + o + k % m) as u32;
            for k in 0..m {
                let (a0, a1, b0, b1) = (s(i, k), s(i, k + 1), s(i + 1, k), s(i + 1, k + 1));
                faces.push(vec![a0, a1, b1]);
                faces.push(vec![a0, b1, b0]);
            }
            o += m;
        }
    }
    for t in haut {
        faces.push(vec![(der * n + t[0]) as u32, (der * n + t[1]) as u32, (der * n + t[2]) as u32]);
    }
    for t in bas {
        faces.push(vec![t[2] as u32, t[1] as u32, t[0] as u32]);
    }
    piece(&sommets, faces, "lofter")
}

/// Chaque profil d'un tableau reçu par le script, en contours (2.90) : un
/// profil donné par ses points y fait un seul contour.
fn profils_contours(d: &Array, quoi: &str) -> R<Vec<Vec<Vec<[f64; 2]>>>> {
    d.iter()
        .enumerate()
        .map(|(i, p)| {
            let a = p.read_lock::<Array>().ok_or(format!("{quoi} : le profil {} n'est pas un tableau", i + 1))?;
            if est_contours(&a) {
                contours(&a, quoi)
            } else {
                Ok(vec![points(&a, quoi)?])
            }
        })
        .collect()
}

fn tableau_contours(l: &[Vec<[f64; 2]>]) -> Array {
    l.iter().map(|c| Dynamic::from_array(tableau(c))).collect()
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
    // Un profil, ou ses contours (2.90) : un tableau de tableaux de points
    e.register_fn("extruder", |l: Array, h: Dynamic| -> R<Piece> {
        if est_contours(&l) {
            extruder_contours(&contours(&l, "extruder")?, num(&h)?)
        } else {
            extruder(&points(&l, "extruder")?, num(&h)?)
        }
    });
    e.register_fn("accorder", |l: Array| -> R<Array> {
        // Des profils à plusieurs contours : accordés contour par contour (2.90)
        if l.iter().any(|p| p.read_lock::<Array>().is_some_and(|a| est_contours(&a))) {
            let r = accorder_contours(&profils_contours(&l, "accorder")?, "accorder")?;
            return Ok(r.iter().map(|p| Dynamic::from_array(tableau_contours(p))).collect());
        }
        let r = crate::profil::accorder(&profils(&l, "accorder")?).map_err(|e| format!("accorder : {e}"))?;
        Ok(r.iter().map(|p| Dynamic::from_array(tableau(p))).collect())
    });
    e.register_fn("melanger", |a: Array, b: Array, t: Dynamic| -> R<Array> {
        if est_contours(&a) || est_contours(&b) {
            // Contour par contour (2.90), sans réorienter : ils viennent d'accorder
            let t = num(&t)?;
            let un = |d: &Array| -> R<Vec<Vec<[f64; 2]>>> {
                if est_contours(d) {
                    d.iter().map(|c| points(&*c.read_lock::<Array>().ok_or("melanger : contour attendu")?, "melanger")).collect()
                } else {
                    Ok(vec![points(d, "melanger")?])
                }
            };
            let (a, b) = (un(&a)?, un(&b)?);
            if a.len() != b.len() {
                return Err(format!("melanger : {} contre {}", nb_contours(a.len()), b.len()).into());
            }
            let mut r = Vec::with_capacity(a.len());
            for (i, (p, q)) in a.iter().zip(&b).enumerate() {
                if p.len() != q.len() {
                    return Err(format!("melanger : contour {} : {} points contre {} (accorder les profils d'abord)", i + 1, p.len(), q.len()).into());
                }
                r.push(p.iter().zip(q).map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]).collect::<Vec<_>>());
            }
            return Ok(tableau_contours(&r));
        }
        let (a, b, t) = (points(&a, "melanger")?, points(&b, "melanger")?, num(&t)?);
        if a.len() != b.len() {
            return Err(format!("melanger : {} points contre {} (accorder les profils d'abord)", a.len(), b.len()).into());
        }
        Ok(tableau(&a.iter().zip(&b).map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]).collect::<Vec<_>>()))
    });
    e.register_fn("lofter", |l: Array, h: Array| -> R<Piece> {
        let hauteurs: Vec<f64> = h.iter().map(num).collect::<R<_>>()?;
        if l.iter().any(|p| p.read_lock::<Array>().is_some_and(|a| est_contours(&a))) {
            return lofter_contours(&profils_contours(&l, "lofter")?, &hauteurs);
        }
        lofter(&profils(&l, "lofter")?, &hauteurs)
    });
    e.register_fn("tubulure", |r: Map, ext: Array| tuber(&r, &ext, &Array::new(), 8));
    e.register_fn("tubulure", |r: Map, ext: Array, int: Array| tuber(&r, &ext, &int, 8));
    e.register_fn("tubulure", |r: Map, ext: Array, int: Array, seg: INT| tuber(&r, &ext, &int, seg));
    e.register_fn("balayage", |r: Map, p: Array, ep: Dynamic| -> R<Piece> { balayer_sections(&r, &p, num(&ep)?, "lisse", 0.0, 8) });
    e.register_fn("balayage", |r: Map, p: Array, ep: Dynamic, seg: INT| -> R<Piece> { balayer_sections(&r, &p, num(&ep)?, "lisse", 0.0, seg) });
    e.register_fn("balayage", |r: Map, p: Array, ep: Dynamic, raccord: &str, seg: INT| -> R<Piece> { balayer_sections(&r, &p, num(&ep)?, raccord, 0.0, seg) });
    e.register_fn("balayage", |r: Map, p: Array, ep: Dynamic, raccord: &str, rot: Dynamic, seg: INT| -> R<Piece> { balayer_sections(&r, &p, num(&ep)?, raccord, num(&rot)?, seg) });
    e.register_fn("balayer", |p: Array, c: Array| balayer(&p, &c, 0.0, 8));
    e.register_fn("balayer", |p: Array, c: Array, r: Dynamic| -> R<Piece> { balayer(&p, &c, num(&r)?, 8) });
    e.register_fn("balayer", |p: Array, c: Array, r: Dynamic, seg: INT| -> R<Piece> { balayer(&p, &c, num(&r)?, seg) });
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
/// `profils` et `reseau` dans `reseaux`. Une erreur du script dit sa ligne.
pub fn executer(p: &Procedure, essai: &HashMap<String, String>, k: f64, niveau: usize, profils: &[Arc<crate::profil::Profil>], reseaux: &[Arc<crate::reseau::Reseau>], arret: Option<Arc<AtomicBool>>) -> Result<Resultat, String> {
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
                // Et tous ses contours (2.90) : orientés s'il est fermé, ses
                // tracés tels quels s'il est ouvert
                let c = if pr.ferme { pr.contours(niveau) } else { pr.traces_points(niveau) };
                scope.push(format!("{nom}_contours"), tableau_contours(&c));
                scope.push(nom, tableau(&pr.points(niveau)))
            }
            Genre::Reseau => {
                let r = reseaux.iter().find(|q| q.id == v).ok_or(format!("{nom} : réseau {v} absent"))?;
                if let Some(d) = r.defauts().first() {
                    return Err(format!("{nom} : réseau « {} » inutilisable, {d}", r.nom));
                }
                let mut m = carte_reseau(r);
                // Ses sections (6.50), avec les points de leur profil
                let mut sections = Array::new();
                for s in &r.sections {
                    let pr = profils.iter().find(|q| q.id == s.profil).ok_or(format!("{nom} : la section à {} % renvoie au profil {}, absent", s.position, s.profil))?;
                    if let Some(d) = pr.defaut() {
                        return Err(format!("{nom} : la section à {} %, profil « {} » inutilisable, {d}", s.position, pr.nom));
                    }
                    if !pr.ferme || pr.contours(niveau).len() > 1 {
                        return Err(format!("{nom} : la section à {} % veut un profil fermé d'un seul contour, pas « {} »", s.position, pr.nom));
                    }
                    let mut x = Map::new();
                    x.insert("position".into(), Dynamic::from_float(s.position));
                    x.insert("profil".into(), Dynamic::from(s.profil.clone()));
                    x.insert("echelle".into(), Dynamic::from_float(s.echelle));
                    x.insert("rotation".into(), Dynamic::from_float(s.rotation));
                    x.insert("points".into(), Dynamic::from_array(tableau(&pr.points(niveau))));
                    sections.push(Dynamic::from_map(x));
                }
                m.insert("sections".into(), Dynamic::from_array(sections));
                scope.push(nom, m)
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
