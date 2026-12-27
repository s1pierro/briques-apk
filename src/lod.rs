//! Le cache des rendus : pour chaque brique, ses niveaux de détail en Wavefront
//! (`rendus/<id>/lod<n>.obj`, avec `brique.mtl` pour la couleur). La recette reste
//! dans le `.brique` ; ces fichiers se recalculent et peuvent être effacés sans rien
//! perdre.
//!
//! Chaque `.obj` commence par des commentaires : l'empreinte (la recette, le niveau
//! et la version du calcul : un fichier dont l'empreinte diffère est périmé), le
//! nombre de triangles, le résumé du diagnostic et les remarques du calcul. Les
//! coordonnées sont celles de la recette (sans recentrage).

use crate::booleens::Volume;
use crate::modele::Brique;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// À changer quand le calcul change de résultat : tous les caches deviennent
/// périmés.
const VERSION_CALCUL: u32 = 3;

/// L'empreinte de la géométrie d'une brique à un niveau : ce qui ne change pas la
/// forme (nom, tags, slots, date) n'y entre pas.
pub fn empreinte(b: &Brique, niveau: usize) -> String {
    let mut g = b.clone();
    g.nom.clear();
    g.tags.clear();
    g.forme.clear();
    g.slots.clear();
    g.modifiee.clear();
    g.origine.clear();
    let texte = format!("{}\nniveau {niveau}\ncalcul {VERSION_CALCUL}\n", crate::stock::ecrire_brique(&g));
    // FNV-1a sur 64 bits
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for o in texte.bytes() {
        h ^= o as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Le dossier des rendus d'une brique.
pub fn dossier(racine: &Path, id: &str) -> PathBuf {
    racine.join("rendus").join(id)
}

pub fn chemin(racine: &Path, id: &str, niveau: usize) -> PathBuf {
    dossier(racine, id).join(format!("lod{niveau}.obj"))
}

/// Le fichier existe et son empreinte est celle-ci (seules les premières lignes
/// sont lues).
pub fn valide(chemin: &Path, empreinte: &str) -> bool {
    use std::io::{BufRead, BufReader};
    let Ok(f) = std::fs::File::open(chemin) else { return false };
    BufReader::new(f).lines().take(8).map_while(Result::ok).any(|l| l.strip_prefix("# empreinte ").map(str::trim) == Some(empreinte))
}

/// Écrit le volume en Wavefront (et la couleur dans `brique.mtl`), par un fichier
/// temporaire renommé : un `.obj` lu est toujours entier.
/// Les faces sont groupées par aspect (`usemtl <id>`, `brique` pour les neutres) ;
/// `noms` sont les aspects de l'arbre, `palette` leurs teintes (pour `brique.mtl`).
/// Le volume et les surfaces ouvertes (5.40, écrites des deux côtés) d'un rendu.
#[allow(clippy::too_many_arguments)]
pub fn ecrire(chemin: &Path, empreinte: &str, v: Option<&Volume>, surfaces: &[crate::csg::Surface], noms: &[String], palette: &crate::csg::Palette, diagnostic: Option<&crate::diagnostic::Diagnostic>, remarques: &[String]) -> Result<(), String> {
    let dir = chemin.parent().ok_or("chemin sans dossier")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (ps, tris, aspects) = crate::csg::triangles_rendu(v, surfaces);
    // Les triangles rangés par aspect
    let mut ordre: Vec<usize> = (0..tris.len()).collect();
    ordre.sort_by_key(|&k| aspects[k]);
    let nom = |a: u16| if a == 0 { "brique".to_string() } else { noms.get(a as usize - 1).cloned().unwrap_or_else(|| "brique".into()) };
    let mut s = String::with_capacity(64 * (ps.len() + 2 * tris.len()) + 512);
    let _ = writeln!(s, "# Briques : rendu en cache, recalculé si la recette change");
    let _ = writeln!(s, "# empreinte {empreinte}");
    let _ = writeln!(s, "# triangles {}", tris.len());
    if let Some(d) = diagnostic {
        let _ = writeln!(s, "# diagnostic {}", d.resume().replace('\n', " "));
        let _ = writeln!(s, "# mesures {}", coder(d));
    }
    if v.is_none() {
        let _ = writeln!(s, "# ouverte");
    }
    for r in remarques {
        let _ = writeln!(s, "# remarque {}", r.replace('\n', " "));
    }
    let _ = writeln!(s, "mtllib brique.mtl");
    for p in &ps {
        let _ = writeln!(s, "v {} {} {}", p[0], p[1], p[2]);
    }
    for &k in &ordre {
        let [a, b, c] = tris[k].map(|i| ps[i]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-30);
        let _ = writeln!(s, "vn {:.6} {:.6} {:.6}", n[0] / l, n[1] / l, n[2] / l);
    }
    let mut groupe = None;
    for (j, &k) in ordre.iter().enumerate() {
        if groupe != Some(aspects[k]) {
            groupe = Some(aspects[k]);
            let _ = writeln!(s, "usemtl {}", nom(aspects[k]));
        }
        let t = tris[k];
        let _ = writeln!(s, "f {}//{} {}//{} {}//{}", t[0] + 1, j + 1, t[1] + 1, j + 1, t[2] + 1, j + 1);
    }
    let tmp = chemin.with_extension("obj.tmp");
    std::fs::write(&tmp, s).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, chemin).map_err(|e| format!("{}: {e}", chemin.display()))?;
    let mut mtl = String::from("# Briques : la couleur de la brique, puis ses aspects\n");
    for a in 0..=noms.len() as u16 {
        let (c, b) = palette.teinte(a);
        let ks = b.unwrap_or(0.0);
        let _ = write!(mtl, "newmtl {}\nKd {:.4} {:.4} {:.4}\nKa 0 0 0\nKs {ks:.3} {ks:.3} {ks:.3}\nd 1\nillum {}\n", nom(a), c[0], c[1], c[2], if b.is_some() { 2 } else { 1 });
    }
    std::fs::write(dir.join("brique.mtl"), mtl).map_err(|e| format!("brique.mtl: {e}"))?;
    Ok(())
}

/// Un rendu relu du cache.
pub struct Lu {
    pub sommets: Vec<[f64; 3]>,
    pub triangles: Vec<[usize; 3]>,
    /// L'aspect de chaque triangle (son groupe `usemtl` ; vide : neutre).
    pub aspects: Vec<String>,
    pub diagnostic: Option<crate::diagnostic::Diagnostic>,
    pub remarques: Vec<String>,
    /// Une brique sans volume, faite de surfaces ouvertes seules (5.40) : rien à
    /// diagnostiquer.
    pub ouverte: bool,
}

/// Relit un `.obj` écrit par `ecrire`, s'il porte cette empreinte.
pub fn lire(chemin: &Path, empreinte: &str) -> Option<Lu> {
    let texte = std::fs::read_to_string(chemin).ok()?;
    let mut lu = Lu { sommets: Vec::new(), triangles: Vec::new(), aspects: Vec::new(), diagnostic: None, remarques: Vec::new(), ouverte: false };
    let mut bonne = false;
    let mut groupe = String::new();
    for l in texte.lines() {
        if let Some(x) = l.strip_prefix("# empreinte ") {
            bonne = x.trim() == empreinte;
            if !bonne {
                return None;
            }
        } else if let Some(x) = l.strip_prefix("# mesures ") {
            lu.diagnostic = decoder(x);
        } else if l == "# ouverte" {
            lu.ouverte = true;
        } else if let Some(x) = l.strip_prefix("usemtl ") {
            groupe = if x.trim() == "brique" { String::new() } else { x.trim().to_string() };
        } else if let Some(x) = l.strip_prefix("# remarque ") {
            lu.remarques.push(x.to_string());
        } else if let Some(x) = l.strip_prefix("v ") {
            let c: Vec<f64> = x.split_whitespace().filter_map(|t| t.parse().ok()).collect();
            if c.len() < 3 {
                return None;
            }
            lu.sommets.push([c[0], c[1], c[2]]);
        } else if let Some(x) = l.strip_prefix("f ") {
            let c: Vec<usize> = x.split_whitespace().filter_map(|t| t.split('/').next()?.parse::<usize>().ok()).collect();
            if c.len() != 3 || c.iter().any(|&i| i == 0 || i > lu.sommets.len()) {
                return None;
            }
            lu.triangles.push([c[0] - 1, c[1] - 1, c[2] - 1]);
            lu.aspects.push(groupe.clone());
        }
    }
    bonne.then_some(lu)
}

/// Le diagnostic en une ligne de nombres (pour l'en-tête du `.obj`), et retour.
pub fn coder(d: &crate::diagnostic::Diagnostic) -> String {
    let f = |x: Option<f64>| x.map_or("-".to_string(), |x| x.to_string());
    let ex = d.exemple.map_or("- - -".to_string(), |p| format!("{} {} {}", p[0], p[1], p[2]));
    format!(
        "{} {} {} {} {} {} {} {} {} {} {} {} {} {ex}",
        d.sommets, d.triangles, d.bords, d.aretes_multiples, d.mal_orientees, d.degeneres, d.sommets_confondus, d.doubles, d.superposes, d.feuilles, d.parois_fines, f(d.epaisseur_min), d.volume
    )
}

pub fn decoder(s: &str) -> Option<crate::diagnostic::Diagnostic> {
    let t: Vec<&str> = s.split_whitespace().collect();
    if t.len() != 16 {
        return None;
    }
    let u = |i: usize| t[i].parse::<usize>().ok();
    let o = |i: usize| if t[i] == "-" { Some(None) } else { t[i].parse::<f64>().ok().map(Some) };
    let exemple = match (o(13)?, o(14)?, o(15)?) {
        (Some(x), Some(y), Some(z)) => Some([x, y, z]),
        _ => None,
    };
    Some(crate::diagnostic::Diagnostic {
        sommets: u(0)?,
        triangles: u(1)?,
        bords: u(2)?,
        aretes_multiples: u(3)?,
        mal_orientees: u(4)?,
        degeneres: u(5)?,
        sommets_confondus: u(6)?,
        doubles: u(7)?,
        superposes: u(8)?,
        feuilles: u(9)?,
        parois_fines: u(10)?,
        epaisseur_min: o(11)?,
        volume: t[12].parse().ok()?,
        exemple,
    })
}

/// L'en-tête seul d'un `.obj` du cache, s'il porte cette empreinte : le nombre de
/// triangles et le diagnostic.
pub fn entete(chemin: &Path, empreinte: &str) -> Option<(usize, Option<crate::diagnostic::Diagnostic>)> {
    use std::io::{BufRead, BufReader};
    let f = std::fs::File::open(chemin).ok()?;
    let (mut bonne, mut triangles, mut diagnostic) = (false, 0, None);
    for l in BufReader::new(f).lines().map_while(Result::ok) {
        if let Some(x) = l.strip_prefix("# empreinte ") {
            bonne = x.trim() == empreinte;
        } else if let Some(x) = l.strip_prefix("# triangles ") {
            triangles = x.trim().parse().unwrap_or(0);
        } else if let Some(x) = l.strip_prefix("# mesures ") {
            diagnostic = decoder(x);
        } else if !l.starts_with('#') {
            break;
        }
    }
    bonne.then_some((triangles, diagnostic))
}
