//! Le format interne de Briques (docs/format-interne.md) : du texte à sections,
//! un fichier par objet. Ici le lecteur et l'écrivain communs, puis les quatre
//! genres : brique, type de slot, liaison, construction.

use crate::modele::{Arbre, Aspect, Brique, Construction, Ddl, Etape, Instance, Liaison, Meca, Repetition, Slot, TypeSlot};
use std::path::{Path, PathBuf};

/// La version du format que ce lecteur comprend et que cet écrivain produit.
pub const VERSION: u32 = 1;

/// Les extensions des fichiers, par genre.
pub const EXT_BRIQUE: &str = "brique";
pub const EXT_SLOT: &str = "slot";
pub const EXT_LIAISON: &str = "liaison";
pub const EXT_CONSTRUCTION: &str = "construction";
pub const EXT_ASPECT: &str = "aspect";

// ── Syntaxe commune ─────────────────────────────────────────────────────────

/// Une section : son chemin (`["brique", "br-x", "slot", "sl-y"]`, vide pour
/// l'en-tête du fichier) et ses clés, dans l'ordre, répétables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub chemin: Vec<String>,
    pub cles: Vec<(String, String)>,
}

impl Section {
    pub fn new(chemin: &[&str]) -> Section {
        Section { chemin: chemin.iter().map(|x| x.to_string()).collect(), cles: Vec::new() }
    }

    pub fn mettre(&mut self, cle: &str, valeur: impl Into<String>) {
        self.cles.push((cle.to_string(), valeur.into()));
    }

    /// La première valeur de `cle`.
    pub fn get(&self, cle: &str) -> Option<&str> {
        self.cles.iter().find(|(k, _)| k == cle).map(|(_, v)| v.as_str())
    }

    /// Toutes les valeurs de `cle`, dans l'ordre.
    pub fn toutes<'a>(&'a self, cle: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.cles.iter().filter(move |(k, _)| k == cle).map(|(_, v)| v.as_str())
    }

    fn texte(&self, cle: &str) -> String {
        self.get(cle).unwrap_or("").to_string()
    }

    /// Le chemin commence-t-il par `debut`, suivi exactement de `reste` mots ?
    fn sous(&self, debut: &[String], reste: usize) -> bool {
        self.chemin.len() == debut.len() + reste && self.chemin.starts_with(debut)
    }
}

/// Un fichier : l'en-tête (`sections[0]`, chemin vide), puis ses sections.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub sections: Vec<Section>,
}

impl Document {
    /// Un document neuf de ce genre : l'en-tête porte `format = briques-<genre> 1`.
    pub fn new(genre: &str) -> Document {
        let mut tete = Section::default();
        tete.mettre("format", format!("briques-{genre} {VERSION}"));
        Document { sections: vec![tete] }
    }

    pub fn tete(&self) -> &Section {
        &self.sections[0]
    }

    /// Vérifie que le document est du genre attendu, dans une version comprise.
    pub fn verifier(&self, genre: &str) -> Result<(), String> {
        let f = self.tete().get("format").ok_or("pas de ligne format")?;
        let (g, v) = f.split_once(' ').ok_or_else(|| format!("format « {f} » illisible"))?;
        if g != format!("briques-{genre}") {
            return Err(format!("{g} au lieu de briques-{genre}"));
        }
        match v.trim().parse::<u32>() {
            Ok(n) if n <= VERSION => Ok(()),
            Ok(n) => Err(format!("version {n}, plus récente que celle de cette application ({VERSION})")),
            Err(_) => Err(format!("version « {v} » illisible")),
        }
    }
}

/// Lit le texte d'un fichier : commentaires `#` et lignes vides ignorés, `[chemin]`
/// ouvre une section, `cle = valeur` sinon.
pub fn lire(texte: &str) -> Result<Document, String> {
    let mut d = Document { sections: vec![Section::default()] };
    for (n, ligne) in texte.lines().enumerate() {
        let l = ligne.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some(c) = l.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            let chemin: Vec<String> = c.split_whitespace().map(String::from).collect();
            if chemin.is_empty() {
                return Err(format!("ligne {} : section sans nom", n + 1));
            }
            d.sections.push(Section { chemin, cles: Vec::new() });
            continue;
        }
        let (k, v) = l.split_once('=').ok_or_else(|| format!("ligne {} : « {l} » sans =", n + 1))?;
        d.sections.last_mut().unwrap().mettre(k.trim(), v.trim());
    }
    Ok(d)
}

/// Écrit un document : l'en-tête, puis chaque section précédée d'une ligne vide.
pub fn ecrire(d: &Document) -> String {
    let mut s = String::new();
    for (i, sec) in d.sections.iter().enumerate() {
        if i > 0 {
            s += &format!("\n[{}]\n", sec.chemin.join(" "));
        }
        for (k, v) in &sec.cles {
            if v.is_empty() {
                s += &format!("{k} =\n");
            } else {
                s += &format!("{k} = {v}\n");
            }
        }
    }
    s
}

// ── Valeurs ─────────────────────────────────────────────────────────────────

/// Un nombre, au plus court qui se relit à l'identique.
fn nb(x: f32) -> String {
    format!("{x}")
}

/// Le pas des places des briques à l'écriture d'une construction : la position au
/// cent-millième d'unité, la rotation (un quaternion) au millionième. Les calculs
/// en flottants laissent des restes (0,0000001 au lieu de 0), dix à cent fois plus
/// petits que ce pas : il les efface sans décaler les vraies valeurs. En mémoire,
/// les places gardent toute leur précision (arrondies à chaque déplacement, elles
/// dériveraient d'un pas à chaque aller-retour).
pub const PAS_POSITION: f64 = 1e-5;
pub const PAS_ROTATION: f64 = 1e-6;

/// `v` arrondi au `pas` (sans « -0 »).
pub fn arrondir<const N: usize>(v: [f32; N], pas: f64) -> [f32; N] {
    v.map(|x| ((x as f64 / pas).round() * pas) as f32 + 0.0)
}

/// La place d'une brique (position, rotation), arrondie.
pub fn arrondir_place(position: [f32; 3], rotation: [f32; 4]) -> ([f32; 3], [f32; 4]) {
    (arrondir(position, PAS_POSITION), arrondir(rotation, PAS_ROTATION))
}

fn vecteur(v: &[f32]) -> String {
    v.iter().map(|x| nb(*x)).collect::<Vec<_>>().join(" ")
}

/// Un vecteur f64 (les transformations des étapes), au plus court qui se relit à
/// l'identique.
fn vecteur64(v: &[f64]) -> String {
    v.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(" ")
}

fn lire_vecteur64<const N: usize>(s: Option<&str>, defaut: [f64; N]) -> [f64; N] {
    let Some(s) = s else { return defaut };
    let v: Vec<f64> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    v.try_into().unwrap_or(defaut)
}

fn lire_vecteur<const N: usize>(s: Option<&str>, defaut: [f32; N]) -> [f32; N] {
    let Some(s) = s else { return defaut };
    let v: Vec<f32> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    v.try_into().unwrap_or(defaut)
}

fn optionnel(x: Option<f32>) -> String {
    x.map(nb).unwrap_or_default()
}

fn lire_optionnel(s: Option<&str>) -> Option<f32> {
    s.and_then(|x| x.parse().ok())
}

pub fn couleur(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn oui_non(b: bool) -> &'static str {
    if b {
        "oui"
    } else {
        "non"
    }
}

// ── Brique ──────────────────────────────────────────────────────────────────

/// Les clés propres d'une brique (sans son id, que porte l'en-tête ou le chemin).
fn cles_brique(b: &Brique, s: &mut Section) {
    s.mettre("nom", &b.nom);
    for t in &b.tags {
        s.mettre("tag", t);
    }
    if !b.famille.is_empty() {
        s.mettre("famille", &b.famille);
    }
    s.mettre("forme", &b.forme);
    s.mettre("modifiee", &b.modifiee);
    if !b.origine.is_empty() {
        s.mettre("origine", &b.origine);
    }
    if !b.aspect.is_empty() {
        s.mettre("aspect", &b.aspect);
    }
    if let Some(a) = &b.csg {
        s.mettre("racine", &a.racine);
    }
}

/// Les slots et les étapes d'une brique, sous le chemin `debut`.
fn sections_brique(b: &Brique, debut: &[&str], out: &mut Vec<Section>) {
    let chemin = |genre: &str, id: &str| {
        let mut c: Vec<&str> = debut.to_vec();
        c.extend([genre, id]);
        Section::new(&c)
    };
    for sl in &b.slots {
        let mut s = chemin("slot", &sl.id);
        s.mettre("type", &sl.type_id);
        s.mettre("position", vecteur64(&sl.position));
        s.mettre("quaternion", vecteur64(&sl.quaternion));
        for r in &sl.repetitions {
            s.mettre("repetition", format!("{} {}", r.nombre, vecteur64(&r.pas)));
        }
        out.push(s);
    }
    for e in b.csg.iter().flat_map(|a| &a.etapes) {
        let mut s = chemin("etape", &e.id);
        s.mettre("genre", &e.genre);
        s.mettre("nom", &e.nom);
        for (k, v) in &e.nombres {
            s.mettre(k, format!("{v}"));
        }
        for (k, v) in &e.renvois {
            s.mettre(k, v);
        }
        if e.translation != [0.0; 3] {
            s.mettre("deplacer", vecteur64(&e.translation));
        }
        if e.rotation != [0.0; 3] {
            s.mettre("tourner", vecteur64(&e.rotation));
        }
        if e.echelle != [1.0; 3] {
            s.mettre("echelle", vecteur64(&e.echelle));
        }
        if !e.visible {
            s.mettre("visible", oui_non(e.visible));
        }
        if !e.maillage.is_empty() {
            s.mettre("maillage", &e.maillage);
        }
        if !e.aspect.is_empty() {
            s.mettre("aspect", &e.aspect);
        }
        if !e.procedure.is_empty() {
            s.mettre("procedure", &e.procedure);
        }
        for (k, v) in &e.valeurs {
            s.mettre(&format!("p.{k}"), v);
        }
        out.push(s);
    }
    // Les maillages que des étapes montrent, dans l'esprit d'un OBJ (indices
    // comptés depuis 1)
    if let Some(a) = &b.csg {
        for m in a.maillages.iter().filter(|m| a.etapes.iter().any(|e| e.maillage == m.id)) {
            let mut s = chemin("maillage", &m.id);
            // Pas `source` : ce mot désignait l'origine rBang, effacée au lancement
            s.mettre("fichier", &m.source);
            for p in &m.sommets {
                s.mettre("v", vecteur64(p));
            }
            for t in &m.triangles {
                s.mettre("f", format!("{} {} {}", t[0] + 1, t[1] + 1, t[2] + 1));
            }
            out.push(s);
        }
        // Les procédures que des étapes exécutent : leur script, une ligne par
        // `ligne`, derrière un `|` qui garde l'indentation
        for p in a.procedures.iter().filter(|p| a.etapes.iter().any(|e| e.procedure == p.id)) {
            let mut s = chemin("procedure", &p.id);
            for l in p.texte.lines() {
                s.mettre("ligne", format!("|{l}"));
            }
            out.push(s);
        }
        // Les profils que ces procédures reçoivent
        let voulus = a.profils_utilises();
        for p in a.profils.iter().filter(|p| voulus.contains(&p.id)) {
            let mut s = chemin("profil", &p.id);
            p.ecrire_cles(&mut s);
            out.push(s);
        }
        // Les réseaux qu'elles reçoivent
        let voulus = a.reseaux_utilises();
        for r in a.reseaux.iter().filter(|r| voulus.contains(&r.id)) {
            let mut s = chemin("reseau", &r.id);
            r.ecrire_cles(&mut s);
            out.push(s);
        }
    }
}

/// Les clés d'une étape qui ne sont pas des paramètres.
const CLES_ETAPE: [&str; 9] = ["genre", "nom", "deplacer", "tourner", "echelle", "visible", "maillage", "aspect", "procedure"];

/// Relit une brique : `tete` porte ses clés, ses slots et étapes sont les sections
/// qui suivent `debut`.
fn brique_de(id: &str, tete: &Section, sections: &[Section], debut: &[String]) -> Brique {
    let ancienne = tete.get("sous_famille").is_some();
    let mut slots = Vec::new();
    let mut etapes = Vec::new();
    let mut maillages = Vec::new();
    let mut procedures = Vec::new();
    let mut profils = Vec::new();
    let mut reseaux = Vec::new();
    for s in sections.iter().filter(|s| s.sous(debut, 2)) {
        let id = s.chemin[debut.len() + 1].clone();
        match s.chemin[debut.len()].as_str() {
            "slot" => slots.push(Slot {
                id,
                type_id: s.texte("type"),
                position: lire_vecteur64(s.get("position"), [0.0; 3]),
                quaternion: lire_vecteur64(s.get("quaternion"), [0.0, 0.0, 0.0, 1.0]),
                repetitions: s
                    .toutes("repetition")
                    .filter_map(|v| {
                        let n: Vec<f64> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                        match n[..] {
                            [nombre, x, y, z] if nombre >= 1.0 => Some(Repetition { nombre: nombre as u32, pas: [x, y, z] }),
                            _ => None,
                        }
                    })
                    .collect(),
            }),
            "etape" => {
                let (mut nombres, mut renvois, mut valeurs) = (Vec::new(), Vec::new(), Vec::new());
                for (k, v) in s.cles.iter().filter(|(k, _)| !CLES_ETAPE.contains(&k.as_str())) {
                    if let Some(p) = k.strip_prefix("p.") {
                        valeurs.push((p.to_string(), v.clone()));
                        continue;
                    }
                    match v.parse::<f64>() {
                        Ok(x) => nombres.push((k.clone(), x)),
                        Err(_) => renvois.push((k.clone(), v.clone())),
                    }
                }
                etapes.push(Etape {
                    id,
                    genre: s.texte("genre"),
                    nom: s.texte("nom"),
                    nombres,
                    renvois,
                    translation: lire_vecteur64(s.get("deplacer"), [0.0; 3]),
                    rotation: lire_vecteur64(s.get("tourner"), [0.0; 3]),
                    echelle: lire_vecteur64(s.get("echelle"), [1.0; 3]),
                    visible: s.get("visible") != Some("non"),
                    maillage: s.texte("maillage"),
                    aspect: s.texte("aspect"),
                    procedure: s.texte("procedure"),
                    valeurs,
                });
            }
            "profil" => {
                if let Ok(p) = crate::profil::Profil::de_section(&id, s) {
                    profils.push(std::sync::Arc::new(p));
                }
            }
            "reseau" => {
                if let Ok(r) = crate::reseau::Reseau::de_section(&id, s) {
                    reseaux.push(std::sync::Arc::new(r));
                }
            }
            "procedure" => {
                let texte: Vec<&str> = s.toutes("ligne").map(|l| l.strip_prefix('|').unwrap_or(l)).collect();
                procedures.push(std::sync::Arc::new(crate::procedure::lire(&id, &texte.join("\n"))));
            }
            "maillage" => {
                let sommets: Vec<[f64; 3]> = s.toutes("v").map(|v| lire_vecteur64(Some(v), [0.0; 3])).collect();
                let n = sommets.len() as u32;
                let triangles = s
                    .toutes("f")
                    .filter_map(|f| {
                        let i: Vec<u32> = f.split_whitespace().filter_map(|x| x.parse::<u32>().ok()).collect();
                        match i[..] {
                            [a, b, c] if (1..=n).contains(&a) && (1..=n).contains(&b) && (1..=n).contains(&c) => Some([a - 1, b - 1, c - 1]),
                            _ => None,
                        }
                    })
                    .collect();
                let source = s.get("fichier").or(s.get("source")).unwrap_or("").to_string();
                maillages.push(std::sync::Arc::new(crate::modele::Maillage { id, source, sommets, triangles }));
            }
            _ => {}
        }
    }
    Brique {
        id: id.to_string(),
        nom: tete.texte("nom"),
        // Avant la 4.60, une famille et une sous-famille : les deux premiers tags.
        // Une sous-famille marque ces fichiers ; sans elle, la famille est le
        // chemin de l'arbre du panneau Briques (7.40)
        tags: match tete.toutes("tag").map(String::from).collect::<Vec<_>>() {
            v if !v.is_empty() => v,
            _ if ancienne => crate::modele::lire_tags(&format!("{},{}", tete.texte("famille"), tete.texte("sous_famille"))),
            _ => Vec::new(),
        },
        famille: if ancienne { String::new() } else { crate::modele::lire_famille(&tete.texte("famille")) },
        couleur: crate::modele::couleur(&tete.texte("couleur")),
        forme: tete.texte("forme"),
        slots,
        csg: tete.get("racine").map(|r| Arbre { racine: r.to_string(), etapes, maillages, procedures, profils, reseaux }),
        modifiee: tete.texte("modifiee"),
        origine: tete.texte("origine"),
        // Avant la 0.58, une brique portait une couleur : elle désigne l'aspect
        // tiré de cette couleur
        aspect: match tete.texte("aspect") {
            a if !a.is_empty() => a,
            _ => tete.get("couleur").and_then(crate::modele::couleur_stricte).map(|c| crate::modele::aspect_de_couleur(c).id).unwrap_or_default(),
        },
    }
}

pub fn ecrire_brique(b: &Brique) -> String {
    let mut d = Document::new(EXT_BRIQUE);
    d.sections[0].mettre("id", &b.id);
    cles_brique(b, &mut d.sections[0]);
    sections_brique(b, &[], &mut d.sections);
    ecrire(&d)
}

pub fn lire_brique(texte: &str) -> Result<Brique, String> {
    let d = lire(texte)?;
    d.verifier(EXT_BRIQUE)?;
    let id = d.tete().get("id").filter(|x| !x.is_empty()).ok_or("brique sans id")?;
    Ok(brique_de(id, d.tete(), &d.sections, &[]))
}

// ── Aspect ──────────────────────────────────────────────────────────────────

pub fn ecrire_aspect(a: &Aspect) -> String {
    let mut d = Document::new(EXT_ASPECT);
    let s = &mut d.sections[0];
    s.mettre("id", &a.id);
    s.mettre("nom", &a.nom);
    s.mettre("couleur", couleur(a.couleur));
    s.mettre("brillance", format!("{}", a.brillance));
    ecrire(&d)
}

pub fn lire_aspect(texte: &str) -> Result<Aspect, String> {
    let d = lire(texte)?;
    d.verifier(EXT_ASPECT)?;
    let t = d.tete();
    let id = t.get("id").filter(|x| !x.is_empty()).ok_or("aspect sans id")?;
    Ok(Aspect { id: id.into(), nom: t.texte("nom"), couleur: crate::modele::couleur(&t.texte("couleur")), brillance: t.get("brillance").and_then(|x| x.parse().ok()).unwrap_or(0.3_f64).clamp(0.0, 1.0) })
}

/// Les procédures de départ : la visserie de MeshCraft (moteur/visserie.js), et
/// l'extrusion d'un profil, la transition d'un profil à un autre et la tubulure.
const PROCEDURES_DE_DEPART: [(&str, &str); 10] = [
    ("balayage", include_str!("../procedures/balayage.procedure")),
    ("vis-iso", include_str!("../procedures/vis-iso.procedure")),
    ("extrusion-profil", include_str!("../procedures/extrusion-profil.procedure")),
    ("tubulure", include_str!("../procedures/tubulure.procedure")),
    ("transition", include_str!("../procedures/transition.procedure")),
    ("ecrou-iso", include_str!("../procedures/ecrou-iso.procedure")),
    ("rondelle-iso", include_str!("../procedures/rondelle-iso.procedure")),
    ("tige-filetee", include_str!("../procedures/tige-filetee.procedure")),
    ("goujon-iso", include_str!("../procedures/goujon-iso.procedure")),
    ("taraudage-iso", include_str!("../procedures/taraudage-iso.procedure")),
];

/// Les aspects de départ, écrits quand le dossier n'existe pas encore : la fonte
/// brute, l'usinage et la peinture d'un cylindre de moteur.
fn aspects_de_depart() -> Vec<Aspect> {
    vec![
        Aspect { id: "as-brut".into(), nom: "brut de fonte".into(), couleur: [0x5e, 0x60, 0x63, 255], brillance: 0.1 },
        Aspect { id: "as-usine".into(), nom: "usiné".into(), couleur: [0xc9, 0xcd, 0xd1, 255], brillance: 0.85 },
        Aspect { id: "as-peint".into(), nom: "peint".into(), couleur: [0x1f, 0x3c, 0xb4, 255], brillance: 0.45 },
    ]
}

// ── Type de slot ────────────────────────────────────────────────────────────

/// La date de la dernière modification d'un type de slot ou d'une liaison, si
/// elle est connue.
fn mettre_date(s: &mut Section, modifiee: &str) {
    if !modifiee.is_empty() {
        s.mettre("modifiee", modifiee);
    }
}

fn type_slot_de(id: &str, s: &Section) -> TypeSlot {
    TypeSlot { id: id.to_string(), nom: s.texte("nom"), modifiee: s.texte("modifiee") }
}

pub fn ecrire_type_slot(t: &TypeSlot) -> String {
    let mut d = Document::new(EXT_SLOT);
    d.sections[0].mettre("id", &t.id);
    d.sections[0].mettre("nom", &t.nom);
    mettre_date(&mut d.sections[0], &t.modifiee);
    ecrire(&d)
}

pub fn lire_type_slot(texte: &str) -> Result<TypeSlot, String> {
    let d = lire(texte)?;
    d.verifier(EXT_SLOT)?;
    let id = d.tete().get("id").filter(|x| !x.is_empty()).ok_or("type de slot sans id")?;
    Ok(type_slot_de(id, d.tete()))
}

// ── Liaison ─────────────────────────────────────────────────────────────────

fn cles_liaison(l: &Liaison, s: &mut Section) {
    s.mettre("nom", &l.nom);
    s.mettre("genre", &l.genre);
    for (a, b) in &l.paires {
        s.mettre("paire", format!("{a} {b}"));
    }
    mettre_date(s, &l.modifiee);
}

fn sections_liaison(l: &Liaison, debut: &[&str], out: &mut Vec<Section>) {
    for (liste, assemblage) in [(&l.ddl, false), (&l.ddl_assemblage, true)] {
        for d in liste {
            let mut c: Vec<&str> = debut.to_vec();
            c.push("ddl");
            if assemblage {
                c.push("assemblage");
            }
            let mut s = Section::new(&c);
            s.mettre("genre", &d.genre);
            s.mettre("axe", vecteur(&d.axe));
            s.mettre("min", optionnel(d.min));
            s.mettre("max", optionnel(d.max));
            s.mettre("pas", optionnel(d.pas));
            if !assemblage || d.amortissement.is_some() {
                s.mettre("amortissement", optionnel(d.amortissement));
            }
            out.push(s);
        }
    }
}

fn liaison_de(id: &str, tete: &Section, sections: &[Section], debut: &[String]) -> Liaison {
    let ddl = |s: &Section| Ddl {
        genre: s.texte("genre"),
        axe: lire_vecteur(s.get("axe"), [0.0; 3]),
        min: lire_optionnel(s.get("min")),
        max: lire_optionnel(s.get("max")),
        pas: lire_optionnel(s.get("pas")),
        amortissement: lire_optionnel(s.get("amortissement")),
    };
    let est = |s: &Section, assemblage: bool| {
        let attendu: &[&str] = if assemblage { &["ddl", "assemblage"] } else { &["ddl"] };
        s.chemin.starts_with(debut) && s.chemin[debut.len()..] == *attendu
    };
    Liaison {
        modifiee: tete.texte("modifiee"),
        id: id.to_string(),
        nom: tete.texte("nom"),
        genre: tete.texte("genre"),
        paires: tete.toutes("paire").filter_map(|p| p.split_once(' ')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect(),
        ddl: sections.iter().filter(|s| est(s, false)).map(ddl).collect(),
        ddl_assemblage: sections.iter().filter(|s| est(s, true)).map(ddl).collect(),
    }
}

pub fn ecrire_liaison(l: &Liaison) -> String {
    let mut d = Document::new(EXT_LIAISON);
    d.sections[0].mettre("id", &l.id);
    cles_liaison(l, &mut d.sections[0]);
    sections_liaison(l, &[], &mut d.sections);
    ecrire(&d)
}

pub fn lire_liaison(texte: &str) -> Result<Liaison, String> {
    let d = lire(texte)?;
    d.verifier(EXT_LIAISON)?;
    let id = d.tete().get("id").filter(|x| !x.is_empty()).ok_or("liaison sans id")?;
    Ok(liaison_de(id, d.tete(), &d.sections, &[]))
}

// ── Construction ────────────────────────────────────────────────────────────

pub fn ecrire_construction(k: &Construction) -> String {
    let mut d = Document::new(EXT_CONSTRUCTION);
    let t = &mut d.sections[0];
    t.mettre("id", &k.id);
    t.mettre("nom", &k.nom);
    t.mettre("modifiee", &k.modifiee);
    if !k.bati.is_empty() {
        t.mettre("bati", &k.bati);
    }
    for i in &k.instances {
        let mut s = Section::new(&["instance", &i.id]);
        s.mettre("brique", &i.brique);
        let (p, r) = arrondir_place(i.position, i.rotation);
        s.mettre("position", vecteur(&p));
        s.mettre("rotation", vecteur(&r));
        d.sections.push(s);
    }
    for b in &k.briques {
        let mut s = Section::new(&["brique", &b.id]);
        cles_brique(b, &mut s);
        d.sections.push(s);
        sections_brique(b, &["brique", &b.id], &mut d.sections);
    }
    for t in &k.types {
        let mut s = Section::new(&["slot", &t.id]);
        s.mettre("nom", &t.nom);
        mettre_date(&mut s, &t.modifiee);
        d.sections.push(s);
    }
    for l in &k.liaisons {
        let mut s = Section::new(&["liaison", &l.id]);
        cles_liaison(l, &mut s);
        d.sections.push(s);
        sections_liaison(l, &["liaison", &l.id], &mut d.sections);
    }
    for a in &k.aspects {
        let mut s = Section::new(&["aspect", &a.id]);
        s.mettre("nom", &a.nom);
        s.mettre("couleur", couleur(a.couleur));
        s.mettre("brillance", format!("{}", a.brillance));
        d.sections.push(s);
    }
    ecrire(&d)
}

pub fn lire_construction(texte: &str) -> Result<Construction, String> {
    let d = lire(texte)?;
    d.verifier(EXT_CONSTRUCTION)?;
    let t = d.tete();
    let mut k = Construction { id: t.texte("id"), nom: t.texte("nom"), modifiee: t.texte("modifiee"), bati: t.texte("bati"), ..Default::default() };
    if k.id.is_empty() {
        return Err("construction sans id".into());
    }
    for s in &d.sections[1..] {
        let [genre, id] = &s.chemin[..] else { continue };
        let debut = [genre.clone(), id.clone()];
        match genre.as_str() {
            "instance" => k.instances.push(Instance {
                id: id.clone(),
                brique: s.texte("brique"),
                position: lire_vecteur(s.get("position"), [0.0; 3]),
                rotation: lire_vecteur(s.get("rotation"), [0.0, 0.0, 0.0, 1.0]),
            }),
            "brique" => k.briques.push(brique_de(id, s, &d.sections, &debut)),
            "slot" => k.types.push(type_slot_de(id, s)),
            "liaison" => k.liaisons.push(liaison_de(id, s, &d.sections, &debut)),
            "aspect" => k.aspects.push(Aspect { id: id.clone(), nom: s.texte("nom"), couleur: crate::modele::couleur(&s.texte("couleur")), brillance: s.get("brillance").and_then(|x| x.parse().ok()).unwrap_or(0.3_f64).clamp(0.0, 1.0) }),
            _ => {}
        }
    }
    // Une construction d'avant la 0.58 : les aspects tirés des couleurs de ses
    // briques
    for b in &k.briques {
        if let Some(c) = crate::modele::couleur_d_aspect(&b.aspect) {
            if !k.aspects.iter().any(|a| a.id == b.aspect) {
                k.aspects.push(crate::modele::aspect_de_couleur(c));
            }
        }
    }
    Ok(k)
}

// ── Disque ──────────────────────────────────────────────────────────────────

/// Le stockage de Briques : ses dossiers sous `racine` (`/sdcard/Briques`).
#[derive(Clone, Debug)]
pub struct Stock {
    pub racine: PathBuf,
}

impl Stock {
    pub fn new(racine: impl Into<PathBuf>) -> Stock {
        Stock { racine: racine.into() }
    }

    pub fn dossier_briques(&self) -> PathBuf {
        self.racine.join("briques")
    }

    pub fn dossier_slots(&self) -> PathBuf {
        self.racine.join("meca").join("slots")
    }

    pub fn dossier_liaisons(&self) -> PathBuf {
        self.racine.join("meca").join("liaisons")
    }

    pub fn dossier_constructions(&self) -> PathBuf {
        self.racine.join("constructions")
    }

    /// Les assemblages en cours des verses (mode Assembleur), au format d'une
    /// construction, hors du catalogue.
    pub fn dossier_brouillons(&self) -> PathBuf {
        self.racine.join("brouillons")
    }

    pub fn enregistrer_brouillon(&self, k: &Construction) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_brouillons(), &k.id, EXT_CONSTRUCTION, &ecrire_construction(k))
    }

    pub fn lire_brouillon(&self, id: &str) -> Result<Construction, String> {
        let chemin = self.dossier_brouillons().join(format!("{id}.{EXT_CONSTRUCTION}"));
        let texte = std::fs::read_to_string(&chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        lire_construction(&texte)
    }

    /// Efface le brouillon `id` (devenu construction, ou son verse supprimé).
    pub fn effacer_brouillon(&self, id: &str) {
        let _ = std::fs::remove_file(self.dossier_brouillons().join(format!("{id}.{EXT_CONSTRUCTION}")));
    }

    pub fn enregistrer_brique(&self, b: &Brique) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_briques(), &b.id, EXT_BRIQUE, &ecrire_brique(b))
    }

    /// La copie de travail du panneau Méca, gardée d'une relance à l'autre (5.90).
    pub fn dossier_meca_gardee(&self) -> PathBuf {
        self.dossier_brouillons().join("meca")
    }

    /// Garde la copie de travail Méca `m` (tous ses types et liaisons, et sa
    /// révision) ; `None` l'efface.
    pub fn garder_meca(&self, m: Option<(&Meca, u32)>) -> Result<(), String> {
        let d = self.dossier_meca_gardee();
        if d.exists() {
            std::fs::remove_dir_all(&d).map_err(|e| format!("{} : {e}", d.display()))?;
        }
        let Some((m, revision)) = m else { return Ok(()) };
        std::fs::create_dir_all(&d).map_err(|e| format!("{} : {e}", d.display()))?;
        for t in &m.types {
            enregistrer(&d.join("slots"), &t.id, EXT_SLOT, &ecrire_type_slot(t))?;
        }
        for l in &m.liaisons {
            enregistrer(&d.join("liaisons"), &l.id, EXT_LIAISON, &ecrire_liaison(l))?;
        }
        std::fs::write(d.join("revision"), revision.to_string()).map_err(|e| format!("revision : {e}"))?;
        Ok(())
    }

    /// La copie de travail Méca gardée, s'il y en a une : la méca et sa révision.
    pub fn meca_gardee(&self) -> Option<(Meca, u32)> {
        let d = self.dossier_meca_gardee();
        let revision = std::fs::read_to_string(d.join("revision")).ok()?.trim().parse().unwrap_or(1);
        let types = lire_dossier(&d.join("slots"), EXT_SLOT, lire_type_slot).objets;
        let liaisons = lire_dossier(&d.join("liaisons"), EXT_LIAISON, lire_liaison).objets;
        Some((Meca { types, liaisons }, revision))
    }

    pub fn enregistrer_type_slot(&self, t: &TypeSlot) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_slots(), &t.id, EXT_SLOT, &ecrire_type_slot(t))
    }

    pub fn enregistrer_liaison(&self, l: &Liaison) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_liaisons(), &l.id, EXT_LIAISON, &ecrire_liaison(l))
    }

    pub fn enregistrer_construction(&self, k: &Construction) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_constructions(), &k.id, EXT_CONSTRUCTION, &ecrire_construction(k))
    }

    /// Met le fichier de la brique `id` à la corbeille ; renvoie où il est.
    pub fn jeter_brique(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_briques(), &self.racine.join("corbeille"), id, EXT_BRIQUE)
    }

    /// Met le fichier du type de slot `id` à la corbeille ; renvoie où il est.
    pub fn jeter_type_slot(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_slots(), &self.racine.join("corbeille"), id, EXT_SLOT)
    }

    /// Met le fichier de la liaison `id` à la corbeille ; renvoie où il est.
    pub fn jeter_liaison(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_liaisons(), &self.racine.join("corbeille"), id, EXT_LIAISON)
    }

    /// Met le fichier de la construction `id` à la corbeille ; renvoie où il est.
    pub fn jeter_construction(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_constructions(), &self.racine.join("corbeille"), id, EXT_CONSTRUCTION)
    }

    /// Efface la ligne `source` (de rBang ou de Briques) des fichiers d'avant la
    /// 0.39 : tout ce que le stockage contient est à Briques. Rend le nombre de
    /// fichiers réécrits.
    pub fn oublier_sources(&self) -> usize {
        // Une seule fois : la marque dit que c'est fait
        let marque = self.racine.join(".sources-oubliees");
        if marque.exists() {
            return 0;
        }
        let mut n = 0;
        let corbeille = self.racine.join("corbeille");
        for d in [self.dossier_briques(), self.dossier_slots(), self.dossier_liaisons(), self.dossier_constructions(), self.dossier_brouillons(), corbeille] {
            let Ok(entrees) = std::fs::read_dir(&d) else { continue };
            for p in entrees.filter_map(|e| e.ok()).map(|e| e.path()) {
                let Ok(t) = std::fs::read_to_string(&p) else { continue };
                // Les sections d'un maillage gardent leur `source` (son fichier OBJ,
                // en 0.54 et 0.55)
                let mut maillage = false;
                let garder: Vec<bool> = t
                    .lines()
                    .map(|l| {
                        if l.starts_with('[') {
                            maillage = l.contains("maillage");
                        }
                        maillage || !(l.starts_with("source = ") || l == "source =")
                    })
                    .collect();
                if garder.iter().all(|g| *g) {
                    continue;
                }
                let mut sans: String = t.lines().zip(&garder).filter(|(_, g)| **g).map(|(l, _)| format!("{l}\n")).collect();
                if !t.ends_with('\n') {
                    sans.pop();
                }
                if std::fs::write(&p, sans).is_ok() {
                    n += 1;
                }
            }
        }
        let _ = std::fs::write(&marque, "Les lignes source d'avant la 0.39 sont effacées.\n");
        n
    }

    /// Une fois : la couleur des briques d'avant la 0.58 devient une référence à
    /// un aspect tiré d'elle, créé dans la bibliothèque. Renvoie le nombre de
    /// briques converties.
    pub fn convertir_couleurs(&self) -> usize {
        let marque = self.racine.join(".couleurs-converties");
        if marque.exists() {
            return 0;
        }
        // Les aspects de départ d'abord, s'il n'y a pas encore de bibliothèque
        let _ = self.aspects();
        let mut n = 0;
        let mut couleurs: Vec<crate::draw::Color> = Vec::new();
        if let Ok(entrees) = std::fs::read_dir(self.dossier_briques()) {
            for p in entrees.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == EXT_BRIQUE)) {
                let Ok(t) = std::fs::read_to_string(&p) else { continue };
                let tete: Vec<&str> = t.lines().take_while(|l| !l.starts_with('[')).collect();
                let Some(i) = tete.iter().position(|l| l.starts_with("couleur =")) else { continue };
                let deja = tete.iter().any(|l| l.starts_with("aspect = "));
                let c = crate::modele::couleur_stricte(tete[i].trim_start_matches("couleur =").trim());
                let mut lignes: Vec<String> = t.lines().map(String::from).collect();
                match (deja, c) {
                    (false, Some(c)) => {
                        lignes[i] = format!("aspect = {}", crate::modele::aspect_de_couleur(c).id);
                        if !couleurs.contains(&c) {
                            couleurs.push(c);
                        }
                    }
                    _ => {
                        lignes.remove(i);
                    }
                }
                let mut s = lignes.join("\n");
                if t.ends_with('\n') {
                    s.push('\n');
                }
                if std::fs::write(&p, s).is_ok() {
                    n += 1;
                }
            }
        }
        let d = self.dossier_aspects();
        for c in couleurs {
            let a = crate::modele::aspect_de_couleur(c);
            if !d.join(format!("{}.{EXT_ASPECT}", a.id)).exists() {
                let _ = enregistrer(&d, &a.id, EXT_ASPECT, &ecrire_aspect(&a));
            }
        }
        let _ = std::fs::write(&marque, "La couleur des briques d'avant la 0.58 est devenue un aspect.\n");
        n
    }

    /// Les couleurs proposées pour régler les aspects (`palette.txt`, une
    /// `#rrggbb` par ligne) ; faites des couleurs des aspects si le fichier manque.
    pub fn palette(&self, aspects: &[Aspect]) -> Vec<crate::draw::Color> {
        let f = self.racine.join("palette.txt");
        match std::fs::read_to_string(&f) {
            Ok(t) => t.lines().filter_map(crate::modele::couleur_stricte).collect(),
            Err(_) => {
                let mut l: Vec<crate::draw::Color> = Vec::new();
                for a in aspects {
                    if !l.contains(&a.couleur) {
                        l.push(a.couleur);
                    }
                }
                let _ = self.ecrire_palette(&l);
                l
            }
        }
    }

    pub fn ecrire_palette(&self, l: &[crate::draw::Color]) -> Result<(), String> {
        let t: String = l.iter().map(|c| format!("{}\n", couleur(*c))).collect();
        std::fs::write(self.racine.join("palette.txt"), t).map_err(|e| format!("palette.txt : {e}"))
    }

    pub fn dossier_procedures(&self) -> PathBuf {
        self.racine.join("procedures")
    }

    /// Les procédures, lues dans l'ordre de leur fichier ; le dossier et celles de
    /// départ (la visserie de MeshCraft) sont créés s'il manque. Une procédure de
    /// départ arrivée avec une version (le Balayage en 6.50) est écrite une fois,
    /// si son fichier manque : le registre `.depart` garde celles déjà offertes,
    /// pour qu'une procédure supprimée ne revienne pas.
    pub fn procedures(&self) -> Vec<crate::procedure::Procedure> {
        let d = self.dossier_procedures();
        if d.exists() || std::fs::create_dir_all(&d).is_ok() {
            let registre = d.join(".depart");
            let offertes = std::fs::read_to_string(&registre).unwrap_or_default();
            let offertes: Vec<&str> = offertes.lines().map(str::trim).collect();
            let mut neuves = false;
            for (id, t) in PROCEDURES_DE_DEPART {
                if offertes.contains(&id) {
                    continue;
                }
                neuves = true;
                let f = d.join(format!("{id}.{}", crate::procedure::EXT));
                if !f.exists() {
                    let _ = std::fs::write(f, t);
                }
            }
            if neuves {
                let tout: String = PROCEDURES_DE_DEPART.iter().map(|(id, _)| format!("{id}\n")).collect();
                let _ = std::fs::write(&registre, tout);
            }
        }
        let Ok(entrees) = std::fs::read_dir(&d) else { return Vec::new() };
        let mut chemins: Vec<PathBuf> = entrees.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == crate::procedure::EXT)).collect();
        chemins.sort();
        chemins
            .iter()
            .filter_map(|p| {
                let id = p.file_stem()?.to_string_lossy().to_string();
                let t = std::fs::read_to_string(p).ok()?;
                Some(crate::procedure::lire(&id, &t))
            })
            .collect()
    }

    pub fn dossier_profils(&self) -> PathBuf {
        self.racine.join("profils")
    }

    /// Les photos à poser en calque sous un profil (1.70).
    pub fn dossier_calques(&self) -> PathBuf {
        self.racine.join("calques")
    }

    /// Les noms des images (jpg, png, webp) du dossier des calques, créé s'il
    /// manque, dans l'ordre alphabétique.
    pub fn calques(&self) -> Result<Vec<String>, String> {
        let d = self.dossier_calques();
        std::fs::create_dir_all(&d).map_err(|e| format!("{} : {e}", d.display()))?;
        let mut l: Vec<String> = std::fs::read_dir(&d)
            .map_err(|e| format!("{} : {e}", d.display()))?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
            .filter(|n| {
                let n = n.to_lowercase();
                [".jpg", ".jpeg", ".png", ".webp"].iter().any(|x| n.ends_with(x))
            })
            .collect();
        l.sort_by_key(|n| n.to_lowercase());
        Ok(l)
    }

    pub fn enregistrer_profil(&self, p: &crate::profil::Profil) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_profils(), &p.id, crate::profil::EXT, &crate::profil::ecrire_fichier(p))
    }

    /// Met le fichier du profil `id` à la corbeille ; renvoie où il est.
    pub fn jeter_profil(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_profils(), &self.racine.join("corbeille"), id, crate::profil::EXT)
    }

    /// Les profils ; le dossier et les profils de départ sont créés s'il manque.
    pub fn profils(&self) -> Lus<crate::profil::Profil> {
        let d = self.dossier_profils();
        if !d.exists() && std::fs::create_dir_all(&d).is_ok() {
            for p in crate::profil::de_depart() {
                let _ = self.enregistrer_profil(&p);
            }
        }
        lire_dossier(&d, crate::profil::EXT, crate::profil::lire)
    }

    pub fn dossier_reseaux(&self) -> PathBuf {
        self.racine.join("reseaux")
    }

    pub fn enregistrer_reseau(&self, r: &crate::reseau::Reseau) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_reseaux(), &r.id, crate::reseau::EXT, &crate::reseau::ecrire_fichier(r))
    }

    /// Met le fichier du réseau `id` à la corbeille ; renvoie où il est.
    pub fn jeter_reseau(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_reseaux(), &self.racine.join("corbeille"), id, crate::reseau::EXT)
    }

    /// Les réseaux ; le dossier et les réseaux de départ sont créés s'il manque.
    pub fn reseaux(&self) -> Lus<crate::reseau::Reseau> {
        let d = self.dossier_reseaux();
        if !d.exists() && std::fs::create_dir_all(&d).is_ok() {
            for r in crate::reseau::de_depart() {
                let _ = self.enregistrer_reseau(&r);
            }
        }
        lire_dossier(&d, crate::reseau::EXT, crate::reseau::lire)
    }

    pub fn dossier_maillages(&self) -> PathBuf {
        self.racine.join("maillages")
    }

    pub fn enregistrer_maillage(&self, m: &crate::maille::Maille) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_maillages(), &m.id, crate::maille::EXT, &crate::maille::ecrire_fichier(m))
    }

    /// Met le fichier du maillage `id` à la corbeille ; renvoie où il est.
    pub fn jeter_maillage(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_maillages(), &self.racine.join("corbeille"), id, crate::maille::EXT)
    }

    /// Les maillages de la bibliothèque (5.10) ; le dossier est créé s'il manque.
    pub fn maillages(&self) -> Lus<crate::maille::Maille> {
        let d = self.dossier_maillages();
        let _ = std::fs::create_dir_all(&d);
        lire_dossier(&d, crate::maille::EXT, crate::maille::lire)
    }

    pub fn dossier_aspects(&self) -> PathBuf {
        self.racine.join("aspects")
    }

    pub fn enregistrer_aspect(&self, a: &Aspect) -> Result<PathBuf, String> {
        enregistrer(&self.dossier_aspects(), &a.id, EXT_ASPECT, &ecrire_aspect(a))
    }

    /// Met le fichier de l'aspect `id` à la corbeille ; renvoie où il est.
    pub fn jeter_aspect(&self, id: &str) -> Result<PathBuf, String> {
        jeter(&self.dossier_aspects(), &self.racine.join("corbeille"), id, EXT_ASPECT)
    }

    /// Les aspects ; le dossier et les aspects de départ sont créés s'il manque.
    pub fn aspects(&self) -> Lus<Aspect> {
        let d = self.dossier_aspects();
        if !d.exists() && std::fs::create_dir_all(&d).is_ok() {
            for a in aspects_de_depart() {
                let _ = enregistrer(&d, &a.id, EXT_ASPECT, &ecrire_aspect(&a));
            }
        }
        lire_dossier(&d, EXT_ASPECT, lire_aspect)
    }

    pub fn briques(&self) -> Lus<Brique> {
        lire_dossier(&self.dossier_briques(), EXT_BRIQUE, lire_brique)
    }

    /// Les types de slots ; le dossier et ceux du socle méca sont créés s'il manque.
    pub fn types_slots(&self) -> Lus<TypeSlot> {
        semer(&self.dossier_slots(), crate::exemples::SOCLE_SLOTS);
        lire_dossier(&self.dossier_slots(), EXT_SLOT, lire_type_slot)
    }

    /// Les liaisons ; le dossier et celles du socle méca sont créés s'il manque.
    pub fn liaisons(&self) -> Lus<Liaison> {
        semer(&self.dossier_liaisons(), crate::exemples::SOCLE_LIAISONS);
        lire_dossier(&self.dossier_liaisons(), EXT_LIAISON, lire_liaison)
    }

    /// Écrit les fichiers des exemples qui manquent au catalogue, sans toucher à
    /// ceux qui y sont ; renvoie (écrits, déjà présents).
    pub fn installer_exemples(&self) -> Result<(usize, usize), String> {
        let (mut ecrits, mut presents) = (0, 0);
        for (chemin, texte) in crate::exemples::EXEMPLES {
            let p = self.racine.join(chemin);
            if p.exists() {
                presents += 1;
                continue;
            }
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("{} : {e}", d.display()))?;
            }
            std::fs::write(&p, texte).map_err(|e| format!("{} : {e}", p.display()))?;
            ecrits += 1;
        }
        Ok((ecrits, presents))
    }

    pub fn constructions(&self) -> Lus<Construction> {
        lire_dossier(&self.dossier_constructions(), EXT_CONSTRUCTION, lire_construction)
    }
}

/// Ce qu'un dossier a donné : les objets lus, et les fichiers refusés avec leur
/// motif.
#[derive(Clone, Debug, Default)]
pub struct Lus<T> {
    pub objets: Vec<T>,
    pub refus: Vec<(String, String)>,
}

/// Écrit `<dossier>/<id>.<ext>` : d'abord à côté, puis renommé, pour ne jamais
/// laisser un fichier à moitié écrit.
/// Crée le dossier `d` avec ces fichiers, s'il n'existe pas encore.
fn semer(d: &Path, fichiers: &[(&str, &str)]) {
    if !d.exists() && std::fs::create_dir_all(d).is_ok() {
        for (nom, texte) in fichiers {
            let _ = std::fs::write(d.join(nom), texte);
        }
    }
}

fn enregistrer(dossier: &Path, id: &str, ext: &str, texte: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return Err(format!("id « {id} » impossible comme nom de fichier"));
    }
    std::fs::create_dir_all(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    let chemin = dossier.join(format!("{id}.{ext}"));
    let provisoire = dossier.join(format!(".{id}.{ext}~"));
    std::fs::write(&provisoire, texte).map_err(|e| format!("{} : {e}", provisoire.display()))?;
    std::fs::rename(&provisoire, &chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
    Ok(chemin)
}

/// Déplace `<dossier>/<id>.<ext>` dans la corbeille, hors du catalogue ; un nom
/// déjà pris dans la corbeille reçoit un numéro.
fn jeter(dossier: &Path, corbeille: &Path, id: &str, ext: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return Err(format!("id « {id} » impossible comme nom de fichier"));
    }
    let chemin = dossier.join(format!("{id}.{ext}"));
    if !chemin.is_file() {
        return Err(format!("{} absent", chemin.display()));
    }
    std::fs::create_dir_all(corbeille).map_err(|e| format!("{} : {e}", corbeille.display()))?;
    let mut dest = corbeille.join(format!("{id}.{ext}"));
    let mut k = 1;
    while dest.exists() {
        dest = corbeille.join(format!("{id}-{k}.{ext}"));
        k += 1;
    }
    std::fs::rename(&chemin, &dest).map_err(|e| format!("{} : {e}", dest.display()))?;
    Ok(dest)
}

/// Lit chaque `*.<ext>` d'un dossier, par ordre de nom. Un dossier absent est vide.
fn lire_dossier<T>(dossier: &Path, ext: &str, lire: fn(&str) -> Result<T, String>) -> Lus<T> {
    let mut lus = Lus { objets: Vec::new(), refus: Vec::new() };
    let Ok(entrees) = std::fs::read_dir(dossier) else { return lus };
    let mut chemins: Vec<PathBuf> = entrees.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == ext)).collect();
    chemins.sort();
    for p in chemins {
        let nom = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| lire(&t)) {
            Ok(x) => lus.objets.push(x),
            Err(e) => lus.refus.push((nom, e)),
        }
    }
    lus
}

/// Une date ISO 8601 (UTC) depuis des millisecondes Unix.
pub fn date_iso(ms: u64) -> String {
    let (s, jours) = (ms / 1000, (ms / 1000 / 86_400) as i64);
    // Jours depuis 1970 en année, mois, jour (calendrier grégorien)
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let j = z - ere * 146_097;
    let a = (j - j / 1460 + j / 36_524 - j / 146_096) / 365;
    let jour_an = j - (365 * a + a / 4 - a / 100);
    let m = (5 * jour_an + 2) / 153;
    let jour = jour_an - (153 * m + 2) / 5 + 1;
    let mois = if m < 10 { m + 3 } else { m - 9 };
    let annee = a + ere * 400 + if mois <= 2 { 1 } else { 0 };
    let t = s % 86_400;
    format!("{annee:04}-{mois:02}-{jour:02}T{:02}:{:02}:{:02}Z", t / 3600, t / 60 % 60, t % 60)
}

/// Complète une construction d'après ses instances : la copie de chaque brique
/// posée (prise dans `sources`, la première trouvée), les types de slots de ces
/// briques et les liaisons qui les relient (celles de `liaisons`, sinon de la
/// méca). Rend les types de slots utilisés mais absents de la méca.
pub fn completer(k: &mut Construction, sources: &[Brique], meca: Option<&Meca>, liaisons: &[Liaison], aspects: &[Aspect]) -> Vec<String> {
    k.briques.clear();
    k.types.clear();
    // Les briques posées, une fois chacune, dans l'ordre de leur première pose
    for i in &k.instances {
        if k.briques.iter().any(|b| b.id == i.brique) {
            continue;
        }
        if let Some(b) = sources.iter().find(|b| b.id == i.brique) {
            k.briques.push(b.clone());
        }
    }
    // Les types de slots de ces briques
    let mut utilises: Vec<&str> = Vec::new();
    for s in k.briques.iter().flat_map(|b| &b.slots) {
        if !utilises.contains(&s.type_id.as_str()) {
            utilises.push(&s.type_id);
        }
    }
    let types = meca.map(|m| m.types.as_slice()).unwrap_or(&[]);
    let mut absents = Vec::new();
    for t in &utilises {
        match types.iter().find(|x| x.id == *t) {
            Some(x) => k.types.push(x.clone()),
            None => absents.push(t.to_string()),
        }
    }
    // Les liaisons dont une paire relie deux de ces types
    let liaisons = if liaisons.is_empty() { meca.map(|m| m.liaisons.as_slice()).unwrap_or(&[]) } else { liaisons };
    let reliees: Vec<Liaison> = liaisons.iter().filter(|l| l.paires.iter().any(|(a, b)| utilises.contains(&a.as_str()) && utilises.contains(&b.as_str()))).cloned().collect();
    k.liaisons = reliees;
    // Les aspects de ces briques : ceux de la bibliothèque, sinon la copie déjà
    // embarquée
    let anciens = std::mem::take(&mut k.aspects);
    let mut ids: Vec<&str> = Vec::new();
    for b in &k.briques {
        for id in std::iter::once(b.aspect.as_str()).chain(b.csg.iter().flat_map(|a| a.etapes.iter().map(|e| e.aspect.as_str()))) {
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let gardes: Vec<Aspect> = ids.iter().filter_map(|id| aspects.iter().chain(&anciens).find(|a| a.id == *id).cloned()).collect();
    k.aspects = gardes;
    absents
}
