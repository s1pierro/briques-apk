//! Le format interne de Briques (docs/format-interne.md) : du texte à sections,
//! un fichier par objet. Ici le lecteur et l'écrivain communs, puis les quatre
//! genres : brique, type de slot, liaison, construction.

use crate::rbang::{Arbre, Brique, Construction, Ddl, Etape, Instance, Liaison, Repetition, Slot, TypeSlot};
use std::path::{Path, PathBuf};

/// La version du format que ce lecteur comprend et que cet écrivain produit.
pub const VERSION: u32 = 1;

/// Les extensions des fichiers, par genre.
pub const EXT_BRIQUE: &str = "brique";
pub const EXT_SLOT: &str = "slot";
pub const EXT_LIAISON: &str = "liaison";
pub const EXT_CONSTRUCTION: &str = "construction";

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

fn couleur(c: [u8; 4]) -> String {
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
    s.mettre("famille", &b.famille);
    s.mettre("sous_famille", &b.sous_famille);
    s.mettre("couleur", couleur(b.couleur));
    s.mettre("forme", &b.forme);
    s.mettre("source", &b.source);
    s.mettre("modifiee", &b.modifiee);
    if !b.origine.is_empty() {
        s.mettre("origine", &b.origine);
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
        out.push(s);
    }
}

/// Les clés d'une étape qui ne sont pas des paramètres.
const CLES_ETAPE: [&str; 6] = ["genre", "nom", "deplacer", "tourner", "echelle", "visible"];

/// Relit une brique : `tete` porte ses clés, ses slots et étapes sont les sections
/// qui suivent `debut`.
fn brique_de(id: &str, tete: &Section, sections: &[Section], debut: &[String]) -> Brique {
    let mut slots = Vec::new();
    let mut etapes = Vec::new();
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
                let (mut nombres, mut renvois) = (Vec::new(), Vec::new());
                for (k, v) in s.cles.iter().filter(|(k, _)| !CLES_ETAPE.contains(&k.as_str())) {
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
                });
            }
            _ => {}
        }
    }
    Brique {
        id: id.to_string(),
        nom: tete.texte("nom"),
        famille: tete.texte("famille"),
        sous_famille: tete.texte("sous_famille"),
        couleur: crate::rbang::couleur(&tete.texte("couleur")),
        forme: tete.texte("forme"),
        slots,
        csg: tete.get("racine").map(|r| Arbre { racine: r.to_string(), etapes }),
        source: tete.texte("source"),
        modifiee: tete.texte("modifiee"),
        origine: tete.texte("origine"),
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

// ── Type de slot ────────────────────────────────────────────────────────────

/// L'origine d'un type de slot ou d'une liaison : rien d'écrit pour ceux de rBang
/// (les fichiers d'avant la 0.19 n'en ont pas).
fn mettre_origine(s: &mut Section, source: &str, modifiee: &str) {
    if source != "rbang" {
        s.mettre("source", source);
        s.mettre("modifiee", modifiee);
    }
}

fn lire_origine(s: &Section) -> (String, String) {
    (s.get("source").filter(|x| !x.is_empty()).unwrap_or("rbang").to_string(), s.texte("modifiee"))
}

fn type_slot_de(id: &str, s: &Section) -> TypeSlot {
    let (source, modifiee) = lire_origine(s);
    TypeSlot { id: id.to_string(), nom: s.texte("nom"), source, modifiee }
}

pub fn ecrire_type_slot(t: &TypeSlot) -> String {
    let mut d = Document::new(EXT_SLOT);
    d.sections[0].mettre("id", &t.id);
    d.sections[0].mettre("nom", &t.nom);
    mettre_origine(&mut d.sections[0], &t.source, &t.modifiee);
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
    mettre_origine(s, &l.source, &l.modifiee);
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
    let (source, modifiee) = lire_origine(tete);
    Liaison {
        source,
        modifiee,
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
    t.mettre("source", &k.source);
    t.mettre("modifiee", &k.modifiee);
    for i in &k.instances {
        let mut s = Section::new(&["instance", &i.id]);
        s.mettre("brique", &i.brique);
        s.mettre("position", vecteur(&i.position));
        s.mettre("rotation", vecteur(&i.rotation));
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
        mettre_origine(&mut s, &t.source, &t.modifiee);
        d.sections.push(s);
    }
    for l in &k.liaisons {
        let mut s = Section::new(&["liaison", &l.id]);
        cles_liaison(l, &mut s);
        d.sections.push(s);
        sections_liaison(l, &["liaison", &l.id], &mut d.sections);
    }
    ecrire(&d)
}

pub fn lire_construction(texte: &str) -> Result<Construction, String> {
    let d = lire(texte)?;
    d.verifier(EXT_CONSTRUCTION)?;
    let t = d.tete();
    let mut k = Construction { id: t.texte("id"), nom: t.texte("nom"), source: t.texte("source"), modifiee: t.texte("modifiee"), ..Default::default() };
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
            _ => {}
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

    pub fn briques(&self) -> Lus<Brique> {
        lire_dossier(&self.dossier_briques(), EXT_BRIQUE, lire_brique)
    }

    pub fn types_slots(&self) -> Lus<TypeSlot> {
        lire_dossier(&self.dossier_slots(), EXT_SLOT, lire_type_slot)
    }

    pub fn liaisons(&self) -> Lus<Liaison> {
        lire_dossier(&self.dossier_liaisons(), EXT_LIAISON, lire_liaison)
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

// ── Import depuis rBang ─────────────────────────────────────────────────────

/// Ce qu'un import a fait d'un genre d'objets.
#[derive(Clone, Debug, Default)]
pub struct Compte {
    pub nouveaux: usize,
    pub mis_a_jour: usize,
    pub inchanges: usize,
    /// Ceux qu'on a modifiés dans Briques : l'import ne les réécrit pas.
    pub gardes: usize,
    pub erreurs: Vec<String>,
}

impl Compte {
    /// Le bilan, accordé : `feminin` pour les briques, les liaisons, les
    /// constructions.
    fn texte(&self, genre: &str, feminin: bool) -> String {
        let accord = |n: usize, singulier: (&str, &str), pluriel: (&str, &str)| {
            let (m, f) = if n > 1 { pluriel } else { singulier };
            format!("{n} {}", if feminin { f } else { m })
        };
        let mut s = format!(
            "{genre} : {}, {}, {}",
            accord(self.nouveaux, ("nouveau", "nouvelle"), ("nouveaux", "nouvelles")),
            accord(self.mis_a_jour, ("mis à jour", "mise à jour"), ("mis à jour", "mises à jour")),
            accord(self.inchanges, ("inchangé", "inchangée"), ("inchangés", "inchangées")),
        );
        if self.gardes > 0 {
            let fin = format!("{}{}", if feminin { "e" } else { "" }, if self.gardes > 1 { "s" } else { "" });
            s += &format!(", {} gardé{fin} (modifié{fin} dans Briques)", self.gardes);
        }
        for e in &self.erreurs {
            s += &format!("\n  {e}");
        }
        s
    }
}

/// Range `objets` dans le stockage : écrit ceux qui manquent ou qui diffèrent de
/// leur fichier, laisse les autres, et ceux que `garder` protège (modifiés dans
/// Briques).
fn ranger<T: PartialEq>(existants: &Lus<T>, objets: &[T], id: fn(&T) -> &str, garder: fn(&T) -> bool, ecrire: impl Fn(&T) -> Result<PathBuf, String>) -> Compte {
    let mut c = Compte::default();
    for o in objets {
        let ancien = existants.objets.iter().find(|x| id(*x) == id(o));
        if ancien.is_some_and(garder) {
            c.gardes += 1;
            continue;
        }
        if ancien == Some(o) {
            c.inchanges += 1;
            continue;
        }
        match ecrire(o) {
            Ok(_) if ancien.is_some() => c.mis_a_jour += 1,
            Ok(_) => c.nouveaux += 1,
            Err(e) => c.erreurs.push(e),
        }
    }
    c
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

/// La construction autonome tirée d'une scène rBang : ses briques posées (la copie
/// embarquée dans la scène, sinon celle du catalogue), les types de slots de ces
/// briques et les liaisons qui les relient. Rend aussi les types de slots utilisés
/// mais absents de la méca.
pub fn construction_de_scene(scene: &Construction, fichier: &str, catalogue: &[Brique], meca: Option<&crate::rbang::Meca>) -> (Construction, Vec<String>) {
    let sources: Vec<Brique> = scene.briques.iter().chain(catalogue).cloned().collect();
    let nom_fichier = Path::new(fichier).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| fichier.to_string());
    let horodatage: String = nom_fichier.chars().filter(|c| c.is_ascii_digit()).collect();
    let date = horodatage.parse::<u64>().ok().map(date_iso).unwrap_or_default();
    let mut k = Construction {
        id: format!("co-{}", if horodatage.is_empty() { "rbang" } else { &horodatage }),
        nom: format!("Construction du {}", date.get(..10).unwrap_or("?")),
        source: nom_fichier,
        modifiee: date,
        instances: scene.instances.clone(),
        ..Default::default()
    };
    let absents = completer(&mut k, &sources, meca, &scene.liaisons);
    (k, absents)
}

/// Complète une construction d'après ses instances : la copie de chaque brique
/// posée (prise dans `sources`, la première trouvée), les types de slots de ces
/// briques et les liaisons qui les relient (celles de `liaisons`, sinon de la
/// méca). Rend les types de slots utilisés mais absents de la méca.
pub fn completer(k: &mut Construction, sources: &[Brique], meca: Option<&crate::rbang::Meca>, liaisons: &[Liaison]) -> Vec<String> {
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
    absents
}

/// Importe les derniers exports de rBang dans le stockage : briques (avec ou sans
/// CSG), types de slots, liaisons, et la construction. Rend le bilan, une ligne
/// par genre.
pub fn importer_rbang(st: &Stock, c: &crate::rbang::Catalogue) -> String {
    let mut r = Vec::new();
    let briques: Vec<Brique> = c.briques().iter().chain(&c.sans_csg).cloned().collect();
    if c.briques.is_some() {
        r.push(ranger(&st.briques(), &briques, |b| &b.id, |_| false, |b| st.enregistrer_brique(b)).texte("briques", true));
    } else {
        r.push("briques : aucun export rbang-bricks dans Download".into());
    }
    let meca = c.meca();
    match meca {
        Some(m) => {
            r.push(ranger(&st.types_slots(), &m.types, |t| &t.id, |t| t.source == "briques", |t| st.enregistrer_type_slot(t)).texte("types de slots", false));
            r.push(ranger(&st.liaisons(), &m.liaisons, |l| &l.id, |l| l.source == "briques", |l| st.enregistrer_liaison(l)).texte("liaisons", true));
            // Les types que citent les liaisons sans que la méca les définisse
            let mut cites: Vec<&str> = Vec::new();
            for (a, b) in m.liaisons.iter().flat_map(|l| &l.paires) {
                for t in [a.as_str(), b.as_str()] {
                    if !m.types.iter().any(|x| x.id == t) && !cites.contains(&t) {
                        cites.push(t);
                    }
                }
            }
            if !cites.is_empty() {
                r.push(format!("  types cités par les liaisons mais absents de la méca : {}", cites.join(", ")));
            }
        }
        None => r.push("méca : aucun export rbang-meca dans Download".into()),
    }
    match (&c.construction, c.construction()) {
        (Some(src), Some(scene)) => {
            let (k, absents) = construction_de_scene(scene, &src.fichier, &briques, meca);
            let mut s = ranger(&st.constructions(), std::slice::from_ref(&k), |k| &k.id, |k| k.source == "briques", |k| st.enregistrer_construction(k)).texte("construction", true);
            s += &format!("\n  {} ({}) : {} briques posées, {} types de briques, {} types de slots, {} liaisons", k.nom, k.id, k.instances.len(), k.briques.len(), k.types.len(), k.liaisons.len());
            if !absents.is_empty() {
                s += &format!("\n  types de slots de ses briques absents de la méca : {}", absents.join(", "));
            }
            r.push(s);
        }
        _ => r.push("construction : aucun export rbang-scene dans Download".into()),
    }
    r.join("\n")
}
