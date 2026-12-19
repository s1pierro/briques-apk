//! Les formats de rBang (github.com/s1pierro/briques), lus depuis ses exports JSON :
//!
//! - `rbang-bricks.json` (Forge › ↓ Exporter) : les briques, par identifiant ;
//! - `rbang-meca.json` (Forge › onglet Méca › ↓ Export méca) : les types de slots et
//!   les liaisons mécaniques ;
//! - `rbang-scene-<horodatage>.json` (Assembleur › Exporter) : les instances posées,
//!   avec les briques utilisées, leurs formes et toutes les liaisons.
//!
//! Pour l'instant, seules les briques qui portent leur arbre CSG (`csgTree`) sont
//! gardées ; les autres (forme seulement nommée par `shapeRef`) sont mises de côté.

use crate::draw::Color;
use crate::json::{self, J};
use std::path::{Path, PathBuf};

/// Une étape d'un arbre CSG : une primitive, une opération booléenne ou une répétition.
#[derive(Clone, Debug, PartialEq)]
pub struct Etape {
    pub id: String,
    /// cube, sphere, cylinder, cone, roundedBox, union, subtract, intersect, repeat.
    pub genre: String,
    pub nom: String,
    /// Les paramètres numériques (x, y, z, r, h, segs, n, dx…).
    pub nombres: Vec<(String, f64)>,
    /// Les renvois à d'autres étapes (a, b, src).
    pub renvois: Vec<(String, String)>,
    /// Appliqués dans cet ordre par rBang : déplacer, tourner (en degrés), mettre à
    /// l'échelle.
    /// En f64, comme les paramètres et comme rBang (JavaScript) : en f32, un
    /// déplacement de -0,4 vaut -0,4000000059604645 et une face qui doit affleurer
    /// laisse une feuille de quelques nanomètres.
    pub translation: [f64; 3],
    pub rotation: [f64; 3],
    pub echelle: [f64; 3],
    pub visible: bool,
}

/// Les genres d'étape que rBang sait évaluer (`csg-utils.js`).
pub const GENRES: [&str; 9] = ["cube", "sphere", "cylinder", "cone", "roundedBox", "union", "subtract", "intersect", "repeat"];

impl Etape {
    pub fn nombre(&self, cle: &str) -> Option<f64> {
        self.nombres.iter().find(|(k, _)| k == cle).map(|(_, v)| *v)
    }
}

/// Un arbre CSG : une liste plate d'étapes reliées par leurs identifiants.
#[derive(Clone, Debug, PartialEq)]
pub struct Arbre {
    pub racine: String,
    pub etapes: Vec<Etape>,
}

impl Arbre {
    pub fn etape(&self, id: &str) -> Option<&Etape> {
        self.etapes.iter().find(|e| e.id == id)
    }

    /// Les défauts de l'arbre : racine absente, renvoi vers une étape absente, genre
    /// inconnu. Vide si l'arbre est complet.
    pub fn defauts(&self) -> Vec<String> {
        let mut d = Vec::new();
        if self.etape(&self.racine).is_none() {
            d.push(format!("racine {} absente", self.racine));
        }
        for e in &self.etapes {
            if !GENRES.contains(&e.genre.as_str()) {
                d.push(format!("{} : genre inconnu « {} »", e.nom, e.genre));
            }
            for (k, v) in &e.renvois {
                if self.etape(v).is_none() {
                    d.push(format!("{} : {k} renvoie à {v}, absente", e.nom));
                }
            }
        }
        d
    }

    /// Le nombre d'étapes de chaque genre, dans l'ordre de `GENRES`, puis les inconnus.
    pub fn compte(&self) -> Vec<(String, usize)> {
        let mut c: Vec<(String, usize)> = Vec::new();
        for e in &self.etapes {
            match c.iter_mut().find(|(g, _)| *g == e.genre) {
                Some((_, n)) => *n += 1,
                None => c.push((e.genre.clone(), 1)),
            }
        }
        c.sort_by_key(|(g, _)| GENRES.iter().position(|x| x == g).unwrap_or(GENRES.len()));
        c
    }
}

/// Un point d'attache d'une brique.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub id: String,
    pub type_id: String,
    /// Dans le repère CSG de la brique (celui des étapes) ; en f64 comme rBang.
    pub position: [f64; 3],
    /// x, y, z, w.
    pub quaternion: [f64; 4],
    /// Les répétitions (`repeats` de rBang) : le slot est recopié `nombre` fois au
    /// pas donné ; plusieurs répétitions font une grille.
    pub repetitions: Vec<Repetition>,
}

/// Une répétition d'un slot : `nombre` slots, décalés de `pas` l'un après l'autre.
#[derive(Clone, Debug, PartialEq)]
pub struct Repetition {
    pub nombre: u32,
    pub pas: [f64; 3],
}

impl Slot {
    /// Le nombre de slots qu'il donne, répétitions étendues.
    pub fn compte(&self) -> usize {
        self.repetitions.iter().map(|r| r.nombre.max(1) as usize).product()
    }

    /// Les slots qu'il donne, répétitions étendues comme `expandSlots` de rBang :
    /// produit des répétitions, la dernière variant le plus vite ; un slot répété
    /// porte l'id `<id>#i_j`.
    pub fn etendre(&self) -> Vec<(String, [f64; 3])> {
        let comptes: Vec<u32> = self.repetitions.iter().map(|r| r.nombre.max(1)).collect();
        if comptes.iter().all(|&n| n <= 1) {
            return vec![(self.id.clone(), self.position)];
        }
        let mut out = Vec::with_capacity(self.compte());
        let mut idx = vec![0u32; comptes.len()];
        loop {
            let mut p = self.position;
            for (a, r) in self.repetitions.iter().enumerate() {
                for (i, x) in p.iter_mut().enumerate() {
                    *x += r.pas[i] * idx[a] as f64;
                }
            }
            out.push((format!("{}#{}", self.id, idx.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("_")), p));
            let mut a = comptes.len();
            loop {
                if a == 0 {
                    return out;
                }
                a -= 1;
                idx[a] += 1;
                if idx[a] < comptes[a] {
                    break;
                }
                idx[a] = 0;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brique {
    pub id: String,
    pub nom: String,
    pub famille: String,
    pub sous_famille: String,
    pub couleur: Color,
    /// Le nom de la forme (`shapeRef`).
    pub forme: String,
    pub slots: Vec<Slot>,
    pub csg: Option<Arbre>,
    /// D'où vient la brique (`rbang` à l'import), et quand elle a changé pour la
    /// dernière fois (date de rBang, puis de Briques).
    pub source: String,
    pub modifiee: String,
    /// Pour une copie faite dans le modeleur : l'id de la brique copiée (vide
    /// sinon).
    pub origine: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeSlot {
    pub id: String,
    pub nom: String,
    /// `rbang` à l'import ; `briques` une fois modifié dans Briques (un nouvel import
    /// ne le réécrit plus), avec la date de la modification.
    pub source: String,
    pub modifiee: String,
}

/// Un degré de liberté d'une liaison.
#[derive(Clone, Debug, PartialEq)]
pub struct Ddl {
    /// rotation ou translation.
    pub genre: String,
    pub axe: [f32; 3],
    pub min: Option<f32>,
    pub max: Option<f32>,
    pub pas: Option<f32>,
    /// `damping` de rBang (degrés de liberté en simulation seulement).
    pub amortissement: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Liaison {
    pub id: String,
    pub nom: String,
    /// `weld` pour une liaison soudée ; vide sinon.
    pub genre: String,
    /// Les couples de types de slots qui s'emboîtent par cette liaison.
    pub paires: Vec<(String, String)>,
    /// Les degrés de liberté en simulation (`dof`) et à l'assemblage (`asmDof`).
    pub ddl: Vec<Ddl>,
    pub ddl_assemblage: Vec<Ddl>,
    /// Comme pour un type de slot : `rbang` ou `briques`, et la date.
    pub source: String,
    pub modifiee: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meca {
    pub types: Vec<TypeSlot>,
    pub liaisons: Vec<Liaison>,
}

impl Meca {
    pub fn nom_type(&self, id: &str) -> Option<&str> {
        self.types.iter().find(|t| t.id == id).map(|t| t.nom.as_str())
    }
}

/// Une brique posée dans une construction.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub id: String,
    pub brique: String,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Construction {
    /// Vides pour une construction lue chez rBang, qui n'en a pas.
    pub id: String,
    pub nom: String,
    pub source: String,
    pub modifiee: String,
    pub instances: Vec<Instance>,
    /// Les briques embarquées (seulement celles qui sont posées), les types de
    /// slots et les liaisons.
    pub briques: Vec<Brique>,
    pub types: Vec<TypeSlot>,
    pub liaisons: Vec<Liaison>,
}

fn texte(j: &J, cle: &str) -> String {
    j.get(cle).and_then(J::txt).unwrap_or("").to_string()
}

fn vecteur<const N: usize>(j: Option<&J>, defaut: [f32; N]) -> [f32; N] {
    j.and_then(|v| v.nombres::<N>()).map(|v| v.map(|x| x as f32)).unwrap_or(defaut)
}

/// Les répétitions d'un slot de rBang : `repeats` (une liste), ou l'ancien
/// `repeat` (une seule).
fn repetitions(s: &J) -> Vec<Repetition> {
    let une = |r: &J| Repetition {
        nombre: r.get("count").and_then(J::num).unwrap_or(1.0).round().max(1.0) as u32,
        pas: r.get("step").and_then(|v| v.nombres::<3>()).unwrap_or([0.0; 3]),
    };
    match (s.get("repeats").and_then(J::liste), s.get("repeat")) {
        (Some(l), _) => l.iter().map(une).collect(),
        (None, Some(r)) if r.get("count").is_some() => vec![une(r)],
        _ => Vec::new(),
    }
}

/// `#rrggbb` en couleur ; gris si illisible.
pub fn couleur(s: &str) -> Color {
    let h = s.trim_start_matches('#');
    let c = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
    match (h.len(), c(0), c(2), c(4)) {
        (6, Some(r), Some(g), Some(b)) => [r, g, b, 255],
        _ => [0x80, 0x80, 0x80, 255],
    }
}

/// Les entrées d'un objet indexé par identifiants (`{ "br-…": {…}, … }`).
fn entrees(j: Option<&J>) -> &[(String, J)] {
    match j {
        Some(J::Objet(o)) => o,
        _ => &[],
    }
}

fn etape(j: &J) -> Etape {
    let (mut nombres, mut renvois) = (Vec::new(), Vec::new());
    for (k, v) in entrees(j.get("params")) {
        match v {
            J::Num(n) => nombres.push((k.clone(), *n)),
            J::Txt(s) => renvois.push((k.clone(), s.clone())),
            _ => {}
        }
    }
    Etape {
        id: texte(j, "id"),
        genre: texte(j, "kind"),
        nom: texte(j, "label"),
        nombres,
        renvois,
        translation: j.get("translate").and_then(|v| v.nombres::<3>()).unwrap_or([0.0; 3]),
        rotation: j.get("rotate").and_then(|v| v.nombres::<3>()).unwrap_or([0.0; 3]),
        echelle: j.get("scale").and_then(|v| v.nombres::<3>()).unwrap_or([1.0; 3]),
        visible: j.get("visible").and_then(J::bool).unwrap_or(true),
    }
}

/// Un arbre CSG : `csgTree` d'une brique, ou une forme `modeler-shape`.
fn arbre(j: &J) -> Option<Arbre> {
    let etapes = j.get("steps")?.liste()?.iter().map(etape).collect();
    Some(Arbre { racine: texte(j, "rootId"), etapes })
}

fn brique(j: &J) -> Brique {
    let slots = j
        .get("slots")
        .and_then(J::liste)
        .unwrap_or(&[])
        .iter()
        .map(|s| Slot {
            id: texte(s, "id"),
            type_id: texte(s, "typeId"),
            position: s.get("position").and_then(|v| v.nombres::<3>()).unwrap_or([0.0; 3]),
            quaternion: s.get("quaternion").and_then(|v| v.nombres::<4>()).unwrap_or([0.0, 0.0, 0.0, 1.0]),
            repetitions: repetitions(s),
        })
        .collect();
    Brique {
        id: texte(j, "id"),
        nom: texte(j, "name").trim().to_string(),
        famille: texte(j, "family"),
        sous_famille: texte(j, "subfamily"),
        couleur: couleur(&texte(j, "color")),
        forme: texte(j, "shapeRef").trim().to_string(),
        slots,
        csg: j.get("csgTree").and_then(arbre),
        source: "rbang".into(),
        modifiee: texte(j, "updatedAt"),
        origine: String::new(),
    }
}

fn ddl(j: Option<&J>) -> Vec<Ddl> {
    let n = |d: &J, k: &str| d.get(k).and_then(J::num).map(|x| x as f32);
    j.and_then(J::liste).unwrap_or(&[]).iter().map(|d| Ddl { genre: texte(d, "type"), axe: vecteur(d.get("axis"), [0.0; 3]), min: n(d, "min"), max: n(d, "max"), pas: n(d, "step"), amortissement: n(d, "damping") }).collect()
}

fn liaisons(j: Option<&J>) -> Vec<Liaison> {
    entrees(j)
        .iter()
        .map(|(id, l)| Liaison {
            id: if texte(l, "id").is_empty() { id.clone() } else { texte(l, "id") },
            nom: texte(l, "name"),
            genre: texte(l, "type"),
            paires: l.get("pairs").and_then(J::liste).unwrap_or(&[]).iter().map(|p| (texte(p, "typeA"), texte(p, "typeB"))).collect(),
            ddl: ddl(l.get("dof")),
            ddl_assemblage: ddl(l.get("asmDof")),
            source: "rbang".into(),
            modifiee: String::new(),
        })
        .collect()
}

fn lire_json(texte: &str) -> Result<J, String> {
    json::lire(texte).ok_or_else(|| "JSON illisible".to_string())
}

/// Les briques d'un export de la Forge.
pub fn lire_briques(t: &str) -> Result<Vec<Brique>, String> {
    let j = lire_json(t)?;
    let e = entrees(Some(&j));
    if e.is_empty() || e.iter().any(|(_, b)| b.get("slots").is_none()) {
        return Err("ce n'est pas un export de briques (rbang-bricks.json)".into());
    }
    Ok(e.iter().map(|(_, b)| brique(b)).collect())
}

/// Les types de slots et les liaisons d'un export méca.
pub fn lire_meca(t: &str) -> Result<Meca, String> {
    let j = lire_json(t)?;
    let types = j.get("slotTypes").ok_or("ce n'est pas un export méca (rbang-meca.json)")?;
    let types = entrees(Some(types)).iter().map(|(id, s)| TypeSlot { id: if texte(s, "id").is_empty() { id.clone() } else { texte(s, "id") }, nom: texte(s, "name"), source: "rbang".into(), modifiee: String::new() }).collect();
    Ok(Meca { types, liaisons: liaisons(j.get("liaisons")) })
}

/// Une construction exportée par l'Assembleur.
pub fn lire_construction(t: &str) -> Result<Construction, String> {
    let j = lire_json(t)?;
    let instances = j.get("instances").and_then(J::liste).ok_or("ce n'est pas un export de construction (rbang-scene-….json)")?;
    let f = |i: &J, k: &str| i.get(k).and_then(J::num).unwrap_or(0.0) as f32;
    let instances = instances
        .iter()
        .map(|i| Instance { id: texte(i, "id"), brique: texte(i, "brickTypeId"), position: [f(i, "px"), f(i, "py"), f(i, "pz")], rotation: [f(i, "qx"), f(i, "qy"), f(i, "qz"), f(i, "qw")] })
        .collect();
    Ok(Construction { instances, briques: entrees(j.get("bricks")).iter().map(|(_, b)| brique(b)).collect(), liaisons: liaisons(j.get("liaisons")), ..Default::default() })
}

/// Un fichier lu : son nom, et son contenu ou l'erreur rencontrée.
#[derive(Clone, Debug)]
pub struct Source<T> {
    pub fichier: String,
    pub lu: Result<T, String>,
}

/// Tout ce qu'on a lu des exports de rBang.
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub dossier: PathBuf,
    /// Les briques gardées (avec leur arbre CSG), et celles mises de côté.
    pub briques: Option<Source<Vec<Brique>>>,
    pub sans_csg: Vec<Brique>,
    pub meca: Option<Source<Meca>>,
    /// La construction d'un export rBang (lu pour l'import seulement).
    pub construction: Option<Source<Construction>>,
    /// Les constructions du stockage de Briques, et les fichiers refusés à la
    /// lecture (nom, motif).
    pub constructions: Vec<Construction>,
    pub refus: Vec<(String, String)>,
}

/// Le fichier le plus récent du dossier dont le nom commence par `debut` et finit par
/// `.json` (le navigateur ajoute « (1) », « (2) »… aux exports de même nom).
pub fn plus_recent(dossier: &Path, debut: &str) -> Option<PathBuf> {
    std::fs::read_dir(dossier)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with(debut) && n.ends_with(".json")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

fn source<T>(dossier: &Path, debut: &str, lire: fn(&str) -> Result<T, String>) -> Option<Source<T>> {
    let p = plus_recent(dossier, debut)?;
    let fichier = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let lu = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| lire(&t));
    Some(Source { fichier, lu })
}

impl Catalogue {
    /// Lit les exports les plus récents du dossier.
    pub fn lire(dossier: &Path) -> Catalogue {
        let mut c = Catalogue { dossier: dossier.to_path_buf(), ..Default::default() };
        c.briques = source(dossier, "rbang-bricks", lire_briques);
        if let Some(Source { lu: Ok(b), .. }) = &mut c.briques {
            let (garder, cote): (Vec<Brique>, Vec<Brique>) = std::mem::take(b).into_iter().partition(|x| x.csg.is_some());
            *b = garder;
            c.sans_csg = cote;
        }
        c.meca = source(dossier, "rbang-meca", lire_meca);
        c.construction = source(dossier, "rbang-scene-", lire_construction);
        c
    }

    /// Le catalogue tiré du stockage de Briques : ses briques, sa méca et ses
    /// constructions.
    pub fn du_stock(st: &crate::stock::Stock) -> Catalogue {
        let mut c = Catalogue { dossier: st.racine.clone(), ..Default::default() };
        let briques = st.briques();
        let (garder, cote): (Vec<Brique>, Vec<Brique>) = briques.objets.into_iter().partition(|x| x.csg.is_some());
        c.briques = Some(Source { fichier: "briques/".into(), lu: Ok(garder) });
        c.sans_csg = cote;
        let (types, liaisons) = (st.types_slots(), st.liaisons());
        c.meca = Some(Source { fichier: "meca/".into(), lu: Ok(Meca { types: types.objets, liaisons: liaisons.objets }) });
        let constructions = st.constructions();
        c.constructions = constructions.objets;
        for (dossier, refus) in [("briques", briques.refus), ("meca/slots", types.refus), ("meca/liaisons", liaisons.refus), ("constructions", constructions.refus)] {
            c.refus.extend(refus.into_iter().map(|(f, e)| (format!("{dossier}/{f}"), e)));
        }
        c
    }

    /// Une brique par son id : dans le catalogue, mises de côté comprises.
    pub fn brique(&self, id: &str) -> Option<&Brique> {
        self.briques().iter().chain(&self.sans_csg).find(|b| b.id == id)
    }

    pub fn briques(&self) -> &[Brique] {
        match &self.briques {
            Some(Source { lu: Ok(b), .. }) => b.as_slice(),
            _ => &[],
        }
    }

    pub fn meca(&self) -> Option<&Meca> {
        self.meca.as_ref().and_then(|s| s.lu.as_ref().ok())
    }

    pub fn construction(&self) -> Option<&Construction> {
        self.construction.as_ref().and_then(|s| s.lu.as_ref().ok())
    }

    /// Le nom d'un type de slot, ou son identifiant s'il n'est pas dans la méca.
    pub fn nom_type<'a>(&'a self, id: &'a str) -> &'a str {
        self.meca().and_then(|m| m.nom_type(id)).unwrap_or(id)
    }

    /// Les types de slots utilisés par les briques ou les liaisons mais absents de la
    /// méca, avec les briques qui s'en servent.
    pub fn types_inconnus(&self) -> Vec<(String, Vec<String>)> {
        let Some(m) = self.meca() else { return Vec::new() };
        let mut r: Vec<(String, Vec<String>)> = Vec::new();
        let mut noter = |t: &str, b: Option<&str>| {
            if m.nom_type(t).is_some() || t.is_empty() {
                return;
            }
            let i = match r.iter().position(|(x, _)| x == t) {
                Some(i) => i,
                None => {
                    r.push((t.to_string(), Vec::new()));
                    r.len() - 1
                }
            };
            if let Some(b) = b {
                if !r[i].1.iter().any(|x| x == b) {
                    r[i].1.push(b.to_string());
                }
            }
        };
        for b in self.briques() {
            for s in &b.slots {
                noter(s.type_id.as_str(), Some(b.nom.as_str()));
            }
        }
        for l in &m.liaisons {
            for (a, b) in &l.paires {
                noter(a, None);
                noter(b, None);
            }
        }
        r
    }

    /// Les briques posées dans la construction `c`, par nombre d'instances : (nom,
    /// nombre, a son arbre CSG). Une brique est cherchée parmi celles que la
    /// construction embarque, puis dans le catalogue (mises de côté comprises).
    pub fn posees(&self, c: &Construction) -> Vec<(String, usize, bool)> {
        let mut r: Vec<(String, usize, bool, String)> = Vec::new();
        for i in &c.instances {
            if let Some(e) = r.iter_mut().find(|e| e.3 == i.brique) {
                e.1 += 1;
                continue;
            }
            let b = c.briques.iter().chain(self.briques()).chain(&self.sans_csg).find(|b| b.id == i.brique);
            let nom = b.map(|b| b.nom.clone()).unwrap_or_else(|| i.brique.clone());
            r.push((nom, 1, b.is_some_and(|b| b.csg.is_some()), i.brique.clone()));
        }
        r.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        r.into_iter().map(|(n, k, c, _)| (n, k, c)).collect()
    }

    /// Un résumé en texte, pour le pilote.
    pub fn resume(&self) -> String {
        let mut r = format!("dossier {}\n", self.dossier.display());
        match &self.briques {
            None => r += "briques : aucun rbang-bricks*.json\n",
            Some(Source { fichier, lu: Err(e) }) => r += &format!("briques : {fichier} : {e}\n"),
            Some(Source { fichier, lu: Ok(b) }) => r += &format!("briques : {fichier} : {} avec CSG, {} mises de côté\n", b.len(), self.sans_csg.len()),
        }
        match &self.meca {
            None => r += "méca : aucun rbang-meca*.json\n",
            Some(Source { fichier, lu: Err(e) }) => r += &format!("méca : {fichier} : {e}\n"),
            Some(Source { fichier, lu: Ok(m) }) => r += &format!("méca : {fichier} : {} types de slots, {} liaisons\n", m.types.len(), m.liaisons.len()),
        }
        let inconnus = self.types_inconnus();
        if !inconnus.is_empty() {
            r += &format!("types de slots inconnus : {}\n", inconnus.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(", "));
        }
        match &self.construction {
            None => {}
            Some(Source { fichier, lu: Err(e) }) => r += &format!("construction : {fichier} : {e}\n"),
            Some(Source { fichier, lu: Ok(c) }) => {
                let sans: usize = self.posees(c).iter().filter(|p| !p.2).map(|p| p.1).sum();
                r += &format!("construction : {fichier} : {} instances dont {sans} sans CSG\n", c.instances.len());
            }
        }
        r += &format!("constructions : {}\n", self.constructions.len());
        for k in &self.constructions {
            r += &format!("  {} ({}) : {} briques posées\n", k.nom, k.id, k.instances.len());
        }
        for (f, e) in &self.refus {
            r += &format!("refusé : {f} : {e}\n");
        }
        for b in self.briques() {
            let d = b.csg.as_ref().map(|a| a.defauts()).unwrap_or_default();
            if !d.is_empty() {
                r += &format!("arbre de {} : {}\n", b.nom, d.join(" ; "));
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRIQUES: &str = r##"{
      "br-1": { "id": "br-1", "name": "plaque ", "shapeRef": "plaque", "color": "#9e0000", "family": "system",
        "slots": [ { "id": "sl-1", "typeId": "st-a", "position": [0, 0.2, 0], "quaternion": [0, 0, 0, 1] },
                   { "id": "sl-2", "typeId": "st-x", "position": [0, 0, 0], "quaternion": [0, 0, 0, 1] } ],
        "csgTree": { "rootId": "s3", "steps": [
          { "id": "s1", "kind": "cube", "label": "corps", "params": { "x": 1, "y": 0.4, "z": 2 }, "translate": [0, 0, 0], "rotate": [0, 0, 0], "scale": [1, 1, 1], "visible": false },
          { "id": "s2", "kind": "cylinder", "label": "plot", "params": { "r": 0.3, "h": 0.2, "segs": 64 }, "translate": [0, 0.3, 0], "rotate": [-90, 0, 0] },
          { "id": "s3", "kind": "union", "label": "tout", "params": { "a": "s1", "b": "s2" }, "visible": true } ] } },
      "br-2": { "id": "br-2", "name": "barre", "shapeRef": "barre", "color": "#bababa", "slots": [] }
    }"##;

    const MECA: &str = r#"{ "slotTypes": { "st-a": { "id": "st-a", "name": "pin" }, "st-b": { "id": "st-b", "name": "hole" } },
      "liaisons": { "li-1": { "id": "li-1", "name": "pivot", "pairs": [ { "typeA": "st-a", "typeB": "st-b" } ],
        "dof": [ { "type": "rotation", "axis": [0, 0, 1], "min": null, "max": null, "step": null, "damping": 0 } ], "asmDof": [] } } }"#;

    #[test]
    fn lit_une_brique_et_son_arbre() {
        let b = lire_briques(BRIQUES).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].nom, "plaque");
        assert_eq!(b[0].couleur, [0x9e, 0, 0, 255]);
        assert_eq!(b[0].slots[0].position, [0.0, 0.2, 0.0]);
        let a = b[0].csg.as_ref().unwrap();
        assert!(a.defauts().is_empty());
        assert_eq!(a.etape("s2").unwrap().rotation, [-90.0, 0.0, 0.0]);
        assert_eq!(a.etape("s2").unwrap().echelle, [1.0; 3]);
        assert_eq!(a.etape("s3").unwrap().renvois, vec![("a".to_string(), "s1".to_string()), ("b".to_string(), "s2".to_string())]);
        assert_eq!(a.compte(), vec![("cube".to_string(), 1), ("cylinder".to_string(), 1), ("union".to_string(), 1)]);
        assert!(b[1].csg.is_none());
    }

    #[test]
    fn un_arbre_incomplet_est_signale() {
        let a = Arbre { racine: "z".into(), etapes: vec![Etape { renvois: vec![("a".into(), "y".into())], ..etape(&J::Objet(vec![])) }] };
        assert_eq!(a.defauts().len(), 3);
    }

    #[test]
    fn lit_la_meca() {
        let m = lire_meca(MECA).unwrap();
        assert_eq!(m.nom_type("st-b"), Some("hole"));
        assert_eq!(m.liaisons[0].paires, vec![("st-a".to_string(), "st-b".to_string())]);
        assert_eq!(m.liaisons[0].ddl[0].axe, [0.0, 0.0, 1.0]);
        assert_eq!(m.liaisons[0].ddl[0].min, None);
        assert!(lire_meca(BRIQUES).is_err());
    }

    #[test]
    fn catalogue_depuis_un_dossier() {
        let d = std::env::temp_dir().join(format!("briques-rbang-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("rbang-bricks.json"), BRIQUES).unwrap();
        std::fs::write(d.join("rbang-meca.json"), MECA).unwrap();
        let scene = r#"{ "version": 1, "instances": [ { "id": "bi-1", "brickTypeId": "br-1", "px": 1, "py": 2, "pz": 3, "qx": 0, "qy": 0, "qz": 0, "qw": 1 },
          { "id": "bi-2", "brickTypeId": "br-2", "px": 0, "py": 0, "pz": 0, "qx": 0, "qy": 0, "qz": 0, "qw": 1 },
          { "id": "bi-3", "brickTypeId": "br-1", "px": 0, "py": 0, "pz": 0, "qx": 0, "qy": 0, "qz": 0, "qw": 1 } ],
          "bricks": {}, "shapes": {}, "liaisons": {} }"#;
        std::fs::write(d.join("rbang-scene-1.json"), scene).unwrap();
        let c = Catalogue::lire(&d);
        std::fs::remove_dir_all(&d).ok();
        assert_eq!(c.briques().len(), 1);
        assert_eq!(c.sans_csg.len(), 1);
        assert_eq!(c.sans_csg[0].nom, "barre");
        assert_eq!(c.nom_type("st-a"), "pin");
        assert_eq!(c.nom_type("st-x"), "st-x");
        assert_eq!(c.types_inconnus(), vec![("st-x".to_string(), vec!["plaque".to_string()])]);
        assert_eq!(c.posees(), vec![("plaque".to_string(), 2, true), ("barre".to_string(), 1, false)]);
        assert_eq!(c.construction().unwrap().instances[0].position, [1.0, 2.0, 3.0]);
    }
}
