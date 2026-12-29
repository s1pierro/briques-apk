//! Les changements de structure d'un arbre CSG (le modeleur, 0.12) : combiner une
//! étape avec une autre, changer d'opération, changer un renvoi, supprimer,
//! dupliquer, prendre pour racine, nettoyer.
//!
//! rBang évalue les étapes dans l'ordre de la liste et n'accepte un renvoi que
//! vers une étape plus haut : après chaque changement, [`ordonner`] remet chaque
//! étape après celles qu'elle utilise.

use crate::modele::{Arbre, Etape, Maillage};
use std::sync::Arc;
use std::collections::{HashMap, HashSet};

/// Les opérations booléennes.
pub const BOOLEENS: [&str; 4] = ["union", "subtract", "intersect", "xor"];

/// Les primitives, dans l'ordre de l'interface.
pub const PRIMITIVES: [&str; 6] = ["cube", "cylinder", "cone", "sphere", "roundedBox", "transition"];

/// Le nom que le Modeler de rBang donne à une étape neuve.
pub fn libelle(genre: &str) -> &'static str {
    match genre {
        "cube" => "Cube",
        "sphere" => "Sphère",
        "cylinder" => "Cylindre",
        "cone" => "Cône",
        "roundedBox" => "Cube arrondi",
        "transition" => "Transition",
        "union" => "Union",
        "subtract" => "Soustraire",
        "intersect" => "Intersection",
        "xor" => "Exclusion",
        "repeat" => "Répétition",
        "maillage" => "Maillage",
        "procedure" => "Procédure",
        _ => "Étape",
    }
}

/// Les paramètres d'une étape neuve, ceux du Modeler de rBang.
fn defauts(genre: &str) -> Vec<(String, f64)> {
    let l: &[(&str, f64)] = match genre {
        "cube" => &[("x", 2.0), ("y", 2.0), ("z", 2.0)],
        "sphere" => &[("r", 1.0), ("segs", 24.0)],
        "cylinder" => &[("r", 0.5), ("h", 2.0), ("segs", 24.0)],
        "cone" => &[("r", 0.8), ("h", 2.0), ("segs", 24.0)],
        "roundedBox" => &[("x", 2.0), ("y", 2.0), ("z", 2.0), ("r", 0.3), ("segs", 8.0)],
        "transition" => &[("rx", 0.5), ("rz", 0.5), ("x", 1.0), ("z", 1.0), ("h_cylindre", 0.5), ("h_transition", 1.0), ("h_prisme", 0.5), ("segs", 24.0), ("segs_transition", 8.0)],
        "repeat" => &[("n", 3.0), ("dx", 2.0), ("dy", 0.0), ("dz", 0.0)],
        _ => &[],
    };
    l.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

/// L'arbre d'une brique neuve : un cube 1 × 1 × 1.
pub fn depart(graine: &mut u64) -> Arbre {
    let mut a = Arbre { racine: String::new(), etapes: Vec::new(), maillages: Vec::new(), procedures: Vec::new(), profils: Vec::new(), reseaux: Vec::new() };
    let id = nouvel_id(&a, graine);
    let mut c = neuve(id.clone(), "cube");
    c.nombres = vec![("x".into(), 1.0), ("y".into(), 1.0), ("z".into(), 1.0)];
    a.etapes.push(c);
    a.racine = id;
    a
}

/// Un id neuf, à la façon de rBang : « step- » et 7 caractères en base 36.
pub fn nouvel_id(a: &Arbre, graine: &mut u64) -> String {
    loop {
        // xorshift : assez pour des ids qui ne se répètent pas dans un arbre
        let mut x = *graine | 1;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *graine = x;
        let mut s = String::from("step-");
        let mut y = x;
        for _ in 0..7 {
            s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(y % 36) as usize] as char);
            y /= 36;
        }
        if a.etape(&s).is_none() {
            return s;
        }
    }
}

fn neuve(id: String, genre: &str) -> Etape {
    Etape {
        id,
        genre: genre.into(),
        nom: libelle(genre).into(),
        nombres: defauts(genre),
        renvois: Vec::new(),
        translation: [0.0; 3],
        rotation: [0.0; 3],
        echelle: [1.0; 3],
        visible: true,
        maillage: String::new(),
        aspect: String::new(),
        procedure: String::new(),
        valeurs: Vec::new(),
    }
}

/// Ajoute à l'arbre un maillage importé et l'étape qui le montre, unie à la
/// racine (qu'elle devient si l'arbre est vide). Rend l'id de l'étape.
pub fn ajouter_maillage(a: &mut Arbre, m: Maillage, nom: &str, graine: &mut u64) -> Result<String, String> {
    if a.maillage(&m.id).is_some() {
        return Err(format!("maillage {} déjà dans la brique", m.id));
    }
    let eid = nouvel_id(a, graine);
    let mut e = neuve(eid.clone(), "maillage");
    e.nom = nom.into();
    e.maillage = m.id.clone();
    a.maillages.push(Arc::new(m));
    a.etapes.push(e);
    if a.etape(&a.racine).is_none() {
        a.racine = eid.clone();
    } else {
        let uid = nouvel_id(a, graine);
        let mut u = neuve(uid.clone(), "union");
        u.renvois.push(("a".into(), a.racine.clone()));
        u.renvois.push(("b".into(), eid.clone()));
        a.etapes.push(u);
        a.racine = uid;
    }
    Ok(eid)
}

fn position(a: &Arbre, id: &str) -> Result<usize, String> {
    a.etapes.iter().position(|e| e.id == id).ok_or_else(|| format!("étape {id} introuvable"))
}

/// Les étapes que `id` utilise, elle comprise.
pub fn descendants(a: &Arbre, id: &str) -> HashSet<String> {
    let mut vu = HashSet::new();
    let mut pile = vec![id.to_string()];
    while let Some(x) = pile.pop() {
        if !vu.insert(x.clone()) {
            continue;
        }
        if let Some(e) = a.etape(&x) {
            pile.extend(e.renvois.iter().map(|(_, r)| r.clone()));
        }
    }
    vu
}

/// Les étapes qui utilisent `id`, de près ou de loin, elle comprise : un renvoi
/// de `id` vers l'une d'elles ferait une boucle.
pub fn ascendants(a: &Arbre, id: &str) -> HashSet<String> {
    a.etapes.iter().filter(|e| descendants(a, &e.id).contains(id)).map(|e| e.id.clone()).collect()
}

/// Les étapes que la racine atteint.
pub fn dans_l_arbre(a: &Arbre) -> HashSet<String> {
    if a.etape(&a.racine).is_some() { descendants(a, &a.racine) } else { HashSet::new() }
}

/// Fait renvoyer vers `nouveau` tout ce qui renvoyait vers `ancien` (la racine
/// comprise), sauf l'étape `sauf`.
fn rediriger(a: &mut Arbre, ancien: &str, nouveau: &str, sauf: &str) {
    for e in a.etapes.iter_mut().filter(|e| e.id != sauf) {
        for (_, r) in e.renvois.iter_mut().filter(|(_, r)| r == ancien) {
            *r = nouveau.into();
        }
    }
    if a.racine == ancien {
        a.racine = nouveau.into();
    }
}

/// Remet chaque étape après celles qu'elle utilise, en bougeant le moins possible :
/// un parcours en profondeur dans l'ordre actuel de la liste.
pub fn ordonner(a: &mut Arbre) {
    let index: HashMap<String, usize> = a.etapes.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect();
    fn visite(a: &Arbre, i: usize, index: &HashMap<String, usize>, etat: &mut [u8], ordre: &mut Vec<usize>) {
        if etat[i] != 0 {
            return; // déjà rangée, ou en cours (boucle : laissée à sa place)
        }
        etat[i] = 1;
        for (_, r) in &a.etapes[i].renvois {
            if let Some(&j) = index.get(r) {
                visite(a, j, index, etat, ordre);
            }
        }
        etat[i] = 2;
        ordre.push(i);
    }
    let mut etat = vec![0u8; a.etapes.len()];
    let mut ordre = Vec::with_capacity(a.etapes.len());
    for i in 0..a.etapes.len() {
        visite(a, i, &index, &mut etat, &mut ordre);
    }
    let mut vieilles: Vec<Option<Etape>> = a.etapes.drain(..).map(Some).collect();
    a.etapes = ordre.into_iter().filter_map(|i| vieilles[i].take()).collect();
}

/// L'autre opérande d'une combinaison.
pub enum Autre {
    /// Une primitive neuve de ce genre.
    Primitive(String),
    /// Une étape existante.
    Etape(String),
    /// Une étape neuve qui exécute cette procédure (de la bibliothèque).
    Procedure(Arc<crate::procedure::Procedure>),
    /// Une étape neuve faite de ce maillage de la bibliothèque, ouvert ou fermé,
    /// placée à cette origine (5.70).
    Maillage(Arc<crate::maille::Maille>, crate::import::Origine),
    /// Une brique (son nom, son arbre) : sa recette copiée dans l'arbre, dans une
    /// enveloppe à son nom (7.30).
    Brique(String, Arc<Arbre>),
}

/// Copie la recette de la brique `b` (son nom `nom`) dans l'arbre `a` (7.30) : ses
/// étapes sous des ids neufs, et les copies de ses maillages, procédures, profils
/// et réseaux qui y manquent (une copie déjà là est gardée). Rend l'enveloppe
/// neuve, une union d'un seul opérande au nom de la brique, autour de sa racine :
/// une chose. Ses slots ne viennent pas : ils ne suivraient pas la chose.
fn greffer(a: &mut Arbre, nom: &str, b: &Arbre, graine: &mut u64) -> Result<String, String> {
    position(b, &b.racine).map_err(|_| format!("« {nom} » n'a pas de racine"))?;
    let sous = descendants(b, &b.racine);
    let mut ids: HashMap<String, String> = HashMap::new();
    for e in b.etapes.iter().filter(|e| sous.contains(&e.id)) {
        let mut n = nouvel_id(a, graine);
        while ids.values().any(|x| *x == n) {
            n = nouvel_id(a, graine);
        }
        ids.insert(e.id.clone(), n);
    }
    let copies: Vec<Etape> = b
        .etapes
        .iter()
        .filter(|e| sous.contains(&e.id))
        .map(|e| {
            let mut c = e.clone();
            c.id = ids[&e.id].clone();
            for (_, r) in c.renvois.iter_mut() {
                if let Some(n) = ids.get(r) {
                    *r = n.clone();
                }
            }
            c
        })
        .collect();
    // Rangées entre elles, les enfants d'abord, même si la brique ne l'était pas
    let mut t = b.clone();
    t.etapes = copies;
    ordonner(&mut t);
    a.etapes.extend(t.etapes);
    for m in &b.maillages {
        if a.maillage(&m.id).is_none() {
            a.maillages.push(m.clone());
        }
    }
    for p in &b.procedures {
        if a.procedure(&p.id).is_none() {
            a.procedures.push(p.clone());
        }
    }
    for p in &b.profils {
        if a.profil(&p.id).is_none() {
            a.profils.push(p.clone());
        }
    }
    for r in &b.reseaux {
        if a.reseau(&r.id).is_none() {
            a.reseaux.push(r.clone());
        }
    }
    let id = nouvel_id(a, graine);
    let mut e = neuve(id.clone(), "union");
    e.nom = nom.into();
    e.renvois.push(("a".into(), ids[&b.racine].clone()));
    // Ajoutées à la fin, dans l'ordre de la brique (les enfants d'abord) : les
    // positions déjà lues par l'appelant restent justes
    a.etapes.push(e);
    Ok(id)
}

/// Une étape `maillage` neuve (5.70) : le maillage est copié dans l'arbre s'il n'y
/// est pas (une copie déjà là est gardée), et placé par son « déplacer » à
/// l'origine voulue, comme le fait le mode Maillage.
fn neuve_maillage(a: &mut Arbre, id: String, m: &crate::maille::Maille, o: crate::import::Origine) -> Result<Etape, String> {
    if a.maillage(&m.id).is_none() {
        a.maillages.push(Arc::new(m.vers_brique()?));
    }
    let d = crate::maille::decalage(m.boite(), m.symetrie, o);
    let mut e = neuve(id, "maillage");
    e.nom = m.nom.clone();
    e.maillage = m.id.clone();
    e.translation = d.map(|x| (x * 0.01 * 1e6).round() / 1e6);
    Ok(e)
}

/// Une étape `procedure` neuve : les valeurs par défaut de la procédure, son
/// unité ; la procédure est copiée dans l'arbre si elle n'y est pas (une copie
/// déjà là est gardée : la mettre à jour est un geste à part).
fn neuve_procedure(a: &mut Arbre, id: String, p: &Arc<crate::procedure::Procedure>) -> Etape {
    if a.procedure(&p.id).is_none() {
        a.procedures.push(p.clone());
    }
    let p = a.procedure(&p.id).unwrap_or(p.as_ref());
    let mut e = neuve(id, "procedure");
    e.nom = p.nom.clone();
    e.procedure = p.id.clone();
    e.nombres = vec![("unite".into(), p.echelle)];
    e.valeurs = crate::procedure::valeurs(p, &HashMap::new());
    e
}

/// Crée l'étape neuve qu'`autre` demande (primitive ou procédure) et rend son id ;
/// `None` pour une étape existante.
fn creer(a: &mut Arbre, autre: &Autre, graine: &mut u64) -> Result<Option<String>, String> {
    let pid = match autre {
        Autre::Etape(_) => return Ok(None),
        Autre::Brique(nom, b) => return greffer(a, nom, b, graine).map(Some),
        _ => nouvel_id(a, graine),
    };
    let e = match autre {
        Autre::Primitive(g) if PRIMITIVES.contains(&g.as_str()) => neuve(pid.clone(), g),
        Autre::Primitive(g) => return Err(format!("primitive inconnue : {g}")),
        Autre::Procedure(p) => neuve_procedure(a, pid.clone(), p),
        Autre::Maillage(m, o) => neuve_maillage(a, pid.clone(), m, *o)?,
        Autre::Etape(_) | Autre::Brique(..) => unreachable!(),
    };
    a.etapes.push(e);
    Ok(Some(pid))
}

/// Remplace la copie de la procédure `p.id` de l'arbre par `p` (la version de la
/// bibliothèque) : ses étapes gardent les valeurs que la nouvelle version
/// accepte encore, les autres reprennent leur défaut.
pub fn mettre_a_jour_procedure(a: &mut Arbre, p: &Arc<crate::procedure::Procedure>) -> Result<(), String> {
    let k = a.procedures.iter().position(|x| x.id == p.id).ok_or("procédure absente de la brique")?;
    a.procedures[k] = p.clone();
    for e in a.etapes.iter_mut().filter(|e| e.procedure == p.id) {
        let garde: HashMap<String, String> = e.valeurs.iter().cloned().collect();
        e.valeurs = crate::procedure::valeurs(p, &garde);
    }
    Ok(())
}

/// Enveloppe l'étape `id` dans une opération neuve `op` (union, subtract,
/// intersect : `id` en a, l'autre en b ; repeat : `id` en src). Ce qui renvoyait
/// vers `id` renvoie vers l'opération. Renvoie l'étape à choisir ensuite : la
/// primitive neuve, sinon l'opération.
pub fn combiner(a: &mut Arbre, id: &str, op: &str, autre: Option<Autre>, graine: &mut u64) -> Result<String, String> {
    position(a, id)?;
    let oid = nouvel_id(a, graine);
    let mut o = neuve(oid.clone(), op);
    let mut choisir = oid.clone();
    if op == "repeat" {
        o.renvois.push(("src".into(), id.into()));
    } else if BOOLEENS.contains(&op) {
        o.renvois.push(("a".into(), id.into()));
        match autre {
            Some(x @ (Autre::Primitive(_) | Autre::Procedure(_) | Autre::Maillage(..) | Autre::Brique(..))) => {
                let pid = creer(a, &x, graine)?.ok_or("opérande manquant")?;
                o.renvois.push(("b".into(), pid.clone()));
                choisir = pid;
            }
            Some(Autre::Etape(b)) => {
                position(a, &b)?;
                if ascendants(a, id).contains(&b) {
                    return Err("cette étape utilise déjà l'étape choisie : le renvoi ferait une boucle".into());
                }
                o.renvois.push(("b".into(), b));
            }
            None => return Err("il manque l'autre opérande".into()),
        }
    } else {
        return Err(format!("opération inconnue : {op}"));
    }
    a.etapes.push(o);
    rediriger(a, id, &oid, &oid);
    ordonner(a);
    Ok(choisir)
}

/// Change l'opération d'une étape booléenne.
pub fn changer_operation(a: &mut Arbre, id: &str, op: &str) -> Result<(), String> {
    let i = position(a, id)?;
    let e = &mut a.etapes[i];
    if !BOOLEENS.contains(&e.genre.as_str()) || !BOOLEENS.contains(&op) {
        return Err("seules union, soustraction et intersection s'échangent".into());
    }
    if e.nom == libelle(&e.genre) {
        e.nom = libelle(op).into();
    }
    e.genre = op.into();
    Ok(())
}

/// Échange a et b d'une étape booléenne.
pub fn echanger(a: &mut Arbre, id: &str) -> Result<(), String> {
    let i = position(a, id)?;
    let e = &mut a.etapes[i];
    if !BOOLEENS.contains(&e.genre.as_str()) {
        return Err("seule une opération booléenne a un a et un b".into());
    }
    for (k, _) in e.renvois.iter_mut() {
        *k = match k.as_str() {
            "a" => "b".into(),
            "b" => "a".into(),
            _ => k.clone(),
        };
    }
    e.renvois.sort_by(|x, y| x.0.cmp(&y.0));
    Ok(())
}

/// Les étapes vers lesquelles `id` peut renvoyer sans faire de boucle.
pub fn cibles_possibles(a: &Arbre, id: &str) -> HashSet<String> {
    let interdites = ascendants(a, id);
    a.etapes.iter().filter(|e| !interdites.contains(&e.id)).map(|e| e.id.clone()).collect()
}

/// Fait renvoyer le paramètre `cle` de `id` vers `cible`.
pub fn changer_renvoi(a: &mut Arbre, id: &str, cle: &str, cible: &str) -> Result<(), String> {
    position(a, cible)?;
    if !cibles_possibles(a, id).contains(cible) {
        return Err("cette étape utilise l'étape choisie : le renvoi ferait une boucle".into());
    }
    let i = position(a, id)?;
    let e = &mut a.etapes[i];
    match e.renvois.iter_mut().find(|(k, _)| k == cle) {
        Some((_, r)) => *r = cible.into(),
        None if (e.genre == "repeat" && cle == "src") || (BOOLEENS.contains(&e.genre.as_str()) && (cle == "a" || cle == "b")) => {
            e.renvois.push((cle.into(), cible.into()));
            e.renvois.sort_by(|x, y| x.0.cmp(&y.0));
        }
        None => return Err(format!("{} n'a pas de renvoi {cle}", e.id)),
    }
    ordonner(a);
    Ok(())
}

/// Ce que [`supprimer`] enlèverait : l'étape, les parents repliés qui disparaissent
/// et les sous-étapes que plus rien n'utilise. Sans rien changer.
pub fn a_supprimer(a: &Arbre, id: &str) -> Result<Vec<String>, String> {
    let mut b = a.clone();
    supprimer(&mut b, id)?;
    Ok(a.etapes.iter().filter(|e| b.etape(&e.id).is_none()).map(|e| e.id.clone()).collect())
}

/// Supprime l'étape `id` en repliant ses parents : une union ou une intersection
/// qui perd un opérande, ou une soustraction qui perd ce qu'elle retire, est
/// remplacée par l'opérande qui reste ; une soustraction qui perd sa base, ou une
/// répétition qui perd son motif, disparaît à son tour. Un parent déplacé, tourné
/// ou mis à l'échelle n'est pas remplacé (on perdrait sa transformation) : il
/// devient une union d'un seul opérande. Les sous-étapes que plus rien n'utilise
/// disparaissent aussi ; celles qui étaient déjà hors de l'arbre restent.
/// Renvoie l'étape à choisir ensuite.
pub fn supprimer(a: &mut Arbre, id: &str) -> Result<Option<String>, String> {
    position(a, id)?;
    if a.racine == id {
        return Err("la racine ne se supprime pas : prends d'abord une autre étape pour racine".into());
    }
    let utilisees: HashSet<String> = a.etapes.iter().flat_map(|e| e.renvois.iter().map(|(_, r)| r.clone())).collect();
    let mut enlever: Vec<String> = Vec::new();
    let mut choisir = None;
    let mut file = vec![id.to_string()];
    while let Some(x) = file.pop() {
        if enlever.contains(&x) {
            continue;
        }
        enlever.push(x.clone());
        let parents: Vec<usize> = (0..a.etapes.len()).filter(|&i| !enlever.contains(&a.etapes[i].id) && a.etapes[i].renvois.iter().any(|(_, r)| *r == x)).collect();
        for p in parents {
            let pe = &a.etapes[p];
            let perdu_base = (pe.genre == "subtract" && pe.renvois.iter().any(|(k, r)| k == "a" && *r == x)) || pe.genre == "repeat";
            let reste: Option<String> = pe.renvois.iter().find(|(_, r)| *r != x).map(|(_, r)| r.clone()).filter(|r| a.etape(r).is_some());
            match (perdu_base, reste) {
                (false, Some(r)) => {
                    let pid = pe.id.clone();
                    let transformee = pe.translation != [0.0; 3] || pe.rotation != [0.0; 3] || pe.echelle != [1.0; 3];
                    if transformee {
                        let pe = &mut a.etapes[p];
                        pe.genre = "union".into();
                        pe.renvois = vec![("a".into(), r)];
                        choisir.get_or_insert(pid);
                    } else {
                        rediriger(a, &pid, &r, &pid);
                        enlever.push(pid);
                        choisir.get_or_insert(r);
                    }
                }
                _ => {
                    if a.racine == pe.id {
                        return Err("supprimer cette étape viderait la racine".into());
                    }
                    file.push(pe.id.clone());
                }
            }
        }
    }
    a.etapes.retain(|e| !enlever.contains(&e.id));
    ramasser(a, &utilisees);
    ordonner(a);
    Ok(choisir.filter(|c| a.etape(c).is_some()))
}

/// Les étapes qu'au moins une autre utilise.
fn utilisees(a: &Arbre) -> HashSet<String> {
    a.etapes.iter().flat_map(|e| e.renvois.iter().map(|(_, r)| r.clone())).collect()
}

/// Retire les sous-étapes que plus rien n'utilise et qui étaient utilisées avant
/// (`avant`) ; celles qui étaient déjà hors de l'arbre restent.
fn ramasser(a: &mut Arbre, avant: &HashSet<String>) {
    let racine = a.racine.clone();
    loop {
        let encore = utilisees(a);
        let n = a.etapes.len();
        a.etapes.retain(|e| e.id == racine || encore.contains(&e.id) || !avant.contains(&e.id));
        if a.etapes.len() == n {
            break;
        }
    }
}

/// Vrai si l'étape a un nom à elle, pas celui qu'une étape neuve reçoit.
fn nommee(e: &Etape) -> bool {
    !e.nom.is_empty() && e.nom != libelle(&e.genre)
}

/// L'opération `vers` prend la place de `de` en haut d'une recette (mode Recette) :
/// elle prend aussi son nom, pour que la chose garde le sien (celui d'une
/// primitive est le titre de sa chose, même s'il est celui de son genre) ; une
/// opération `de` reprend le nom de son genre, une primitive garde le sien
/// (c'est sa ligne).
fn transmettre_nom(a: &mut Arbre, de: &str, vers: &str) {
    let (Ok(i), Ok(j)) = (position(a, de), position(a, vers)) else { return };
    let d = &a.etapes[i];
    let titre = nommee(d) || (d.renvois.is_empty() && !d.nom.is_empty());
    if !titre || nommee(&a.etapes[j]) {
        return;
    }
    a.etapes[j].nom = a.etapes[i].nom.clone();
    if !a.etapes[i].renvois.is_empty() {
        a.etapes[i].nom = libelle(&a.etapes[i].genre).into();
    }
}

/// Le mode Recette : ajoute une ligne à la fin de la chose `id`, en l'enveloppant
/// dans l'opération `op` (union, subtract, intersect avec `autre` ; repeat). La
/// chose garde son nom. Renvoie (l'opération, l'étape de la ligne neuve : la
/// primitive neuve, la chose ajoutée, ou la répétition).
pub fn ajouter_en_fin(a: &mut Arbre, id: &str, op: &str, autre: Option<Autre>, graine: &mut u64) -> Result<(String, String), String> {
    // Une chose dans son enveloppe (union d'un seul opérande, sans
    // transformation) : l'enveloppe devient l'opération, et garde son nom
    let i = position(a, id)?;
    if enveloppe(&a.etapes[i]) {
        let b = match (op, autre) {
            ("repeat", _) => None,
            (_, Some(x @ (Autre::Primitive(_) | Autre::Procedure(_) | Autre::Maillage(..) | Autre::Brique(..)))) => creer(a, &x, graine)?,
            (_, Some(Autre::Etape(b))) => {
                position(a, &b)?;
                if ascendants(a, id).contains(&b) {
                    return Err("cette étape utilise déjà l'étape choisie : le renvoi ferait une boucle".into());
                }
                Some(b)
            }
            (_, None) => return Err("il manque l'autre opérande".into()),
        };
        if op != "repeat" && !BOOLEENS.contains(&op) {
            return Err(format!("opération inconnue : {op}"));
        }
        let e = &mut a.etapes[i];
        if e.nom == libelle(&e.genre) {
            e.nom = libelle(op).into();
        }
        e.genre = op.into();
        match &b {
            None => {
                e.renvois[0].0 = "src".into();
                e.nombres = defauts(op);
            }
            Some(b) => e.renvois.push(("b".into(), b.clone())),
        }
        ordonner(a);
        return Ok((id.into(), b.unwrap_or_else(|| id.into())));
    }
    let choisir = combiner(a, id, op, autre, graine)?;
    let oid = a
        .etapes
        .iter()
        .find(|e| e.genre == op && e.renvois.first().is_some_and(|(k, r)| (k == "a" || k == "src") && r == id))
        .map(|e| e.id.clone())
        .ok_or("l'opération neuve est introuvable")?;
    transmettre_nom(a, id, &oid);
    // Une étape existante : la ligne neuve est la sienne, pas celle de l'opération
    let choisir = match a.etape(&oid).and_then(|o| o.renvois.iter().find(|(k, _)| k == "b")) {
        Some((_, b)) if choisir == oid => b.clone(),
        _ => choisir,
    };
    Ok((oid, choisir))
}

/// Le mode Recette : prépare une transformation (0 déplacer, 1 tourner, 2 échelle)
/// à la fin de la chose `id`. L'étape l'applique après ses autres transformations
/// (déplacer, tourner, puis échelle) : si elle en a déjà une qui vient après,
/// la chose est enveloppée dans une union d'un seul opérande, qui portera la
/// nouvelle. Renvoie l'étape qui la porte.
pub fn preparer_transformation(a: &mut Arbre, id: &str, genre: usize, graine: &mut u64) -> Result<String, String> {
    let e = &a.etapes[position(a, id)?];
    let apres = [e.rotation != [0.0; 3], e.echelle != [1.0; 3]];
    if !apres.iter().enumerate().any(|(k, x)| *x && k + 1 > genre) {
        return Ok(id.into());
    }
    let oid = nouvel_id(a, graine);
    let mut o = neuve(oid.clone(), "union");
    o.renvois.push(("a".into(), id.into()));
    a.etapes.push(o);
    rediriger(a, id, &oid, &oid);
    transmettre_nom(a, id, &oid);
    ordonner(a);
    Ok(oid)
}

/// Le mode Recette : retire une ligne en repliant l'opération `id` sur son renvoi
/// `garder` (« a » : retire l'opérande b ; « src » : retire la répétition). Ce qui
/// renvoyait vers `id` renvoie vers ce qui reste ; une opération transformée reste,
/// en union d'un seul opérande, pour garder sa transformation. `detacher` : ce qui
/// est lâché (une chose) reste dans l'arbre, libre, avec ce qu'il utilise ;
/// sinon, les sous-étapes que plus rien n'utilise disparaissent.
pub fn replier(a: &mut Arbre, id: &str, garder: &str, detacher: bool) -> Result<(), String> {
    let i = position(a, id)?;
    let reste = a.etapes[i].renvois.iter().find(|(k, _)| k == garder).map(|(_, r)| r.clone()).ok_or("rien à garder : la ligne ne se retire pas")?;
    position(a, &reste)?;
    let mut avant = utilisees(a);
    let est_libre = libre(a, id);
    if detacher {
        for (k, r) in &a.etapes[i].renvois {
            if k != garder {
                avant.remove(r);
            }
        }
    }
    // L'opération qui portait le nom d'une chose et se réduit à une forme
    // devient son enveloppe : la chose garde son nom, la forme le sien ; de même
    // autour d'un départ-chose (voir `depart_chose`)
    let garder_nom = nommee(&a.etapes[i]) && a.etape(&reste).is_some_and(|r| (r.renvois.is_empty() && r.nom != a.etapes[i].nom) || depart_chose(r));
    // Le reste est un départ-chose : la chose qu'il marque
    let marquee = a.etape(&reste).filter(|r| depart_chose(r)).map(|r| r.renvois[0].1.clone());
    // Une chose libre (rien ne l'utilise) : ce qui reste devient la chose libre,
    // et le ramassage ne doit pas l'emporter (un marqueur seul n'est pas une
    // chose : c'est celle qu'il marque)
    if est_libre {
        avant.remove(marquee.as_ref().unwrap_or(&reste));
    }
    let e = &mut a.etapes[i];
    if e.translation != [0.0; 3] || e.rotation != [0.0; 3] || e.echelle != [1.0; 3] || garder_nom {
        e.genre = "union".into();
        e.renvois = vec![("a".into(), reste)];
        e.nombres.clear();
    } else {
        rediriger(a, id, &reste, id);
        // Un marqueur garde son sens au départ d'une chose (en a, en src) : il
        // reste, rien ne s'y dissout ; en opérande b ou en racine, la chose
        // qu'il marque prend sa place
        if let Some(c) = &marquee {
            for e in a.etapes.iter_mut() {
                for (_, r) in e.renvois.iter_mut().filter(|(k, r)| k == "b" && r == &reste) {
                    *r = c.clone();
                }
            }
            if a.racine == reste {
                a.racine = c.clone();
            }
        }
        // Une chose qui se réduit à une autre opération lui laisse son nom
        if a.etape(&reste).is_some_and(|r| !r.renvois.is_empty()) {
            transmettre_nom(a, id, &reste);
        }
        a.etapes.retain(|e| e.id != id);
    }
    ramasser(a, &avant);
    ordonner(a);
    Ok(())
}

/// Vrai si rien n'utilise l'étape `id` et qu'elle n'est pas la racine : une chose
/// libre du mode Recette.
pub fn libre(a: &Arbre, id: &str) -> bool {
    a.racine != id && a.etape(id).is_some() && !a.etapes.iter().any(|e| e.renvois.iter().any(|(_, r)| r == id))
}

/// Le mode Recette : une nouvelle chose libre, « Chose n » : une enveloppe (union
/// d'un seul opérande) autour d'une primitive de ce genre, qui garde son nom
/// générique ; le nom de la chose et celui de sa première ligne sont ainsi
/// déliés. Partie d'une chose existante, elle l'a pour départ (voir
/// `depart_chose`). Renvoie l'id de l'enveloppe.
pub fn nouvelle_chose(a: &mut Arbre, debut: &Autre, graine: &mut u64) -> Result<String, String> {
    let n = numero_chose(a);
    let pid = match debut {
        // Une chose existante : le départ de la nouvelle, dans son marqueur
        Autre::Etape(c) => {
            position(a, c)?;
            marquer_depart(a, c, graine)
        }
        _ => creer(a, debut, graine)?.ok_or("une chose neuve commence par une primitive, une procédure, un maillage ou une chose")?,
    };
    let id = nouvel_id(a, graine);
    let mut e = neuve(id.clone(), "union");
    e.nom = format!("Chose {n}");
    e.renvois.push(("a".into(), pid));
    a.etapes.push(e);
    Ok(id)
}

/// Le numéro de la prochaine « Chose n ».
fn numero_chose(a: &Arbre) -> u32 {
    a.etapes.iter().filter_map(|e| e.nom.strip_prefix("Chose ").and_then(|k| k.parse::<u32>().ok())).max().unwrap_or(0) + 1
}

/// Le mode Recette (3.40) : enveloppe la forme `id` (une primitive ou une
/// procédure) dans une chose neuve, à la place qu'elle occupait ; ce qui la
/// renvoyait renvoie à la chose, la géométrie ne change pas. Au départ d'une
/// chose (en a, ou en src), la chose neuve passe dans un marqueur de départ,
/// sans quoi la lecture la déroulerait sur place. La forme garde ses
/// transformations. Une forme nommée donne son nom à la chose et reprend le nom
/// de son genre (celui de sa procédure) ; sinon la chose est « Chose n ».
/// Renvoie l'étape de la chose.
pub fn envelopper(a: &mut Arbre, id: &str, graine: &mut u64) -> Result<String, String> {
    let i = position(a, id)?;
    if !a.etapes[i].renvois.is_empty() {
        return Err("seule une primitive ou une procédure s'enveloppe dans une chose".into());
    }
    let renvois: Vec<(usize, usize)> = a.etapes.iter().enumerate().flat_map(|(j, e)| e.renvois.iter().enumerate().filter(|(_, (_, r))| r == id).map(move |(k, _)| (j, k))).collect();
    if renvois.len() > 1 {
        return Err("cette forme sert à plusieurs endroits : elle est déjà une chose".into());
    }
    let e = &a.etapes[i];
    let generique: String = if e.genre == "procedure" { a.procedure(&e.procedure).map_or_else(|| libelle("procedure").to_string(), |p| p.nom.clone()) } else { libelle(&e.genre).into() };
    let nom = if nommee(e) && e.nom != generique {
        std::mem::replace(&mut a.etapes[i].nom, generique)
    } else {
        format!("Chose {}", numero_chose(a))
    };
    let w = nouvel_id(a, graine);
    let mut c = neuve(w.clone(), "union");
    c.nom = nom;
    c.renvois.push(("a".into(), id.into()));
    a.etapes.push(c);
    match renvois.first() {
        Some(&(j, k)) => {
            let cible = if a.etapes[j].renvois[k].0 == "b" { w.clone() } else { marquer_depart(a, &w, graine) };
            a.etapes[j].renvois[k].1 = cible;
        }
        // La racine, ou une forme libre : la chose prend sa place
        None if a.racine == id => a.racine = w.clone(),
        None => {}
    }
    ordonner(a);
    Ok(w)
}

/// Le mode Recette : donne le nom `nom` à la chose `id`. Une chose qui n'est
/// qu'une forme (une primitive ou une procédure, et ses transformations) passe
/// d'abord dans une enveloppe, qui porte le nom de la chose : la forme garde le
/// sien, et les deux noms restent indépendants. Renvoie l'étape de la chose.
pub fn nommer_chose(a: &mut Arbre, id: &str, nom: &str, graine: &mut u64) -> Result<String, String> {
    let i = position(a, id)?;
    let nom = nom.trim();
    if !a.etapes[i].renvois.is_empty() || a.etapes[i].nom == nom {
        a.etapes[i].nom = nom.into();
        return Ok(id.into());
    }
    let w = nouvel_id(a, graine);
    let mut e = neuve(w.clone(), "union");
    e.nom = nom.into();
    e.renvois.push(("a".into(), id.into()));
    a.etapes.push(e);
    rediriger(a, id, &w, &w);
    ordonner(a);
    Ok(w)
}

/// Une union d'un seul opérande, sans transformation : une enveloppe.
fn enveloppe(e: &Etape) -> bool {
    e.genre == "union" && e.renvois.len() == 1 && e.renvois[0].0 == "a" && e.translation == [0.0; 3] && e.rotation == [0.0; 3] && e.echelle == [1.0; 3]
}

/// Le mode Recette : dissout le départ-chose `id` (son marqueur) dans la chose
/// qui le prend pour départ : ses étapes deviennent les premières de celle-ci,
/// sans rien changer à la géométrie. Refusé pour une chose qui sert aussi
/// ailleurs (il faudrait la dupliquer).
pub fn dissoudre(a: &mut Arbre, id: &str) -> Result<(), String> {
    let i = position(a, id)?;
    if !depart_chose(&a.etapes[i]) {
        return Err("seule une chose au départ d'une autre se dissout".into());
    }
    let c = a.etapes[i].renvois[0].1.clone();
    if a.etapes.iter().flat_map(|e| e.renvois.iter()).filter(|(_, r)| *r == c).count() > 1 {
        return Err("cette chose sert aussi ailleurs : elle ne se dissout pas".into());
    }
    rediriger(a, id, &c, id);
    a.etapes.retain(|e| e.id != id);
    ordonner(a);
    Ok(())
}

/// Le nom du marqueur d'un départ-chose (voir `depart_chose`).
pub const DEPART: &str = "départ";

/// Le marqueur d'un départ-chose (mode Recette) : une enveloppe nommée
/// « départ », au départ (en a, ou en src) d'une chose, autour d'une autre chose.
/// Sans lui, la lecture déroule sur place un départ qui ne sert qu'ici : la chose
/// qu'il est se fondrait dans celle qui l'emploie.
pub fn depart_chose(e: &Etape) -> bool {
    enveloppe(e) && e.nom == DEPART
}

/// Met la chose `c` dans un marqueur de départ neuf ; rend l'id du marqueur.
fn marquer_depart(a: &mut Arbre, c: &str, graine: &mut u64) -> String {
    let id = nouvel_id(a, graine);
    let mut e = neuve(id.clone(), "union");
    e.nom = DEPART.into();
    e.renvois.push(("a".into(), c.into()));
    a.etapes.push(e);
    id
}

fn transformee(e: &Etape) -> bool {
    e.translation != [0.0; 3] || e.rotation != [0.0; 3] || e.echelle != [1.0; 3]
}

/// Une enveloppe qui ne sert à rien : la replier ne perd pas de nom (son nom est
/// celui de son genre, ou passe à l'opération qu'elle enveloppe, ou est déjà
/// celui de ce qu'elle enveloppe). L'enveloppe nommée d'une nouvelle chose reste.
pub fn enveloppe_vide(a: &Arbre, e: &Etape) -> bool {
    enveloppe(e) && !depart_chose(e) && a.etape(&e.renvois[0].1).is_some_and(|r| !nommee(e) || (!r.renvois.is_empty() && !depart_chose(r)) || r.nom == e.nom)
}

/// Le mode Recette : retire une transformation (0 déplacer, 1 tourner, 2 échelle)
/// de l'étape `id` ; une union d'un seul opérande qui ne transforme plus rien
/// est repliée.
pub fn neutraliser(a: &mut Arbre, id: &str, genre: usize) -> Result<(), String> {
    let i = position(a, id)?;
    let e = &mut a.etapes[i];
    match genre {
        0 => e.translation = [0.0; 3],
        1 => e.rotation = [0.0; 3],
        _ => e.echelle = [1.0; 3],
    }
    if enveloppe_vide(a, &a.etapes[i]) {
        replier(a, id, "a", false)?;
    }
    Ok(())
}

/// Duplique l'étape `id` et ses sous-étapes (ids neufs ; une sous-étape partagée
/// n'est copiée qu'une fois) et réunit la copie à l'original par une union neuve.
/// Renvoie la copie, à choisir ensuite.
pub fn dupliquer(a: &mut Arbre, id: &str, graine: &mut u64) -> Result<String, String> {
    let copie = copier(a, id, &HashSet::from([id.to_string()]), graine)?;
    combiner(a, id, "union", Some(Autre::Etape(copie.clone())), graine)?;
    Ok(copie)
}

/// Le mode Recette : une copie indépendante de la chose `id`, libre (rien ne
/// l'utilise) ; les choses qu'elle utilise sont copiées aussi (`choses` : les
/// étapes qui sont des choses, dont les copies prennent « (copie) » au nom).
pub fn copier_chose(a: &mut Arbre, id: &str, choses: &HashSet<String>, graine: &mut u64) -> Result<String, String> {
    let mut renommer: HashSet<String> = choses.intersection(&descendants(a, id)).cloned().collect();
    renommer.insert(id.to_string());
    copier(a, id, &renommer, graine)
}

/// Copie l'étape `id` et ses sous-étapes (ids neufs ; une sous-étape partagée
/// n'est copiée qu'une fois, et ses copies restent partagées entre elles) ; les
/// étapes de `renommer` prennent « (copie) » au nom. Renvoie la copie de `id`.
fn copier(a: &mut Arbre, id: &str, renommer: &HashSet<String>, graine: &mut u64) -> Result<String, String> {
    position(a, id)?;
    let sous = descendants(a, id);
    let mut ids: HashMap<String, String> = HashMap::new();
    for e in a.etapes.iter().filter(|e| sous.contains(&e.id)) {
        let n = nouvel_id(a, graine);
        ids.insert(e.id.clone(), n);
    }
    let copies: Vec<Etape> = a
        .etapes
        .iter()
        .filter(|e| sous.contains(&e.id))
        .map(|e| {
            let mut c = e.clone();
            c.id = ids[&e.id].clone();
            for (_, r) in c.renvois.iter_mut() {
                if let Some(n) = ids.get(r) {
                    *r = n.clone();
                }
            }
            if renommer.contains(&e.id) {
                c.nom = format!("{} (copie)", if e.nom.is_empty() { &e.id } else { &e.nom });
            }
            if e.id == id {
                c.visible = true;
            }
            c
        })
        .collect();
    a.etapes.extend(copies);
    Ok(ids[id].clone())
}

/// Le mode Recette (7.00) : un arbre neuf fait de la chose `id` et de ses
/// sous-étapes, `id` pour racine ; il ne garde que les maillages, procédures,
/// réseaux et profils dont elles se servent.
pub fn extraire_chose(a: &Arbre, id: &str) -> Result<Arbre, String> {
    position(a, id)?;
    let sous = descendants(a, id);
    let mut b = a.clone();
    b.racine = id.into();
    b.etapes.retain(|e| sous.contains(&e.id));
    for e in b.etapes.iter_mut().filter(|e| e.id == id) {
        e.visible = true;
    }
    let maillages: HashSet<String> = b.etapes.iter().filter(|e| e.genre == "maillage").map(|e| e.maillage.clone()).collect();
    let procedures: HashSet<String> = b.etapes.iter().filter(|e| e.genre == "procedure").map(|e| e.procedure.clone()).collect();
    b.maillages.retain(|m| maillages.contains(&m.id));
    b.procedures.retain(|p| procedures.contains(&p.id));
    b.completer_reseaux(&[]);
    b.completer_profils(&[]);
    Ok(b)
}

/// Prend `id` pour racine.
pub fn prendre_racine(a: &mut Arbre, id: &str) -> Result<(), String> {
    position(a, id)?;
    a.racine = id.into();
    Ok(())
}

/// Retire les étapes que la racine n'atteint pas ; renvoie leur nombre.
pub fn nettoyer(a: &mut Arbre) -> usize {
    let garder = dans_l_arbre(a);
    let n = a.etapes.len();
    a.etapes.retain(|e| garder.contains(&e.id));
    n - a.etapes.len()
}

/// Une ligne de recette, pour réécrire une chose dans un autre ordre (mode
/// Recette).
#[derive(Clone, Debug, PartialEq)]
pub enum Pas {
    /// La première ligne : l'étape de départ.
    Depart(String),
    /// Une opération (son étape) et son opérande b.
    Operation(String, String),
    /// Une transformation (0 déplacer, 1 tourner, 2 échelle) et ses valeurs.
    Transformation(usize, [f64; 3]),
    /// Une répétition (son étape).
    Repetition(String),
}

/// Les étapes de la chose `haut` : en descendant par a (ou src) tant que l'étape
/// ne sert qu'ici, jusqu'à une primitive (comprise), une chose utilisée ailleurs
/// ou un marqueur de départ-chose (non compris) ; et parmi elles, les enveloppes (unions d'un seul opérande).
fn chaine(a: &Arbre, haut: &str) -> Result<(HashSet<String>, Vec<String>), String> {
    let mut renvoyee: HashMap<&str, usize> = HashMap::new();
    for e in &a.etapes {
        for (_, r) in &e.renvois {
            *renvoyee.entry(r.as_str()).or_default() += 1;
        }
    }
    let (mut dans, mut enveloppes) = (HashSet::new(), Vec::new());
    let mut s = haut.to_string();
    loop {
        let e = a.etape(&s).ok_or_else(|| format!("étape {s} introuvable"))?;
        if !dans.insert(s.clone()) {
            return Err("la chose boucle sur elle-même".into());
        }
        let Some((_, n)) = e.renvois.iter().find(|(k, _)| k == "a" || k == "src") else { break };
        if e.genre == "union" && e.renvois.len() == 1 {
            enveloppes.push(s.clone());
        }
        if renvoyee.get(n.as_str()).copied().unwrap_or(0) > 1 || a.etape(n).is_some_and(depart_chose) {
            break;
        }
        match a.etape(n) {
            Some(x) if x.renvois.is_empty() => {
                dans.insert(n.clone());
                break;
            }
            Some(_) => s = n.clone(),
            None => break,
        }
    }
    Ok((dans, enveloppes))
}

/// Le mode Recette : réécrit la chose `haut` d'après ses lignes `pas`, dans leur
/// nouvel ordre. Chaque opération et chaque répétition garde son étape (son b,
/// son chanfrein) et prend pour a ce qui précède ; chaque transformation se pose
/// sur l'étape en cours, ou sur une union d'un seul opérande quand cette étape en
/// porte déjà une qui s'applique après (déplacer, tourner, puis échelle) ou
/// appartient à une autre chose. Ce qui utilisait la chose utilise son nouveau
/// haut, qui prend son nom. Renvoie le nouveau haut.
pub fn reecrire_chose(a: &mut Arbre, haut: &str, pas: &[Pas], graine: &mut u64) -> Result<String, String> {
    let (dans, enveloppes) = chaine(a, haut)?;
    // Une chose qui devient le départ (un échange avec lui) passe dans un
    // marqueur, pour rester une chose, même si elle sert aussi ailleurs (elle
    // pourrait cesser d'y servir) ; un marqueur qui devient un opérande b n'a
    // plus de raison d'être : l'opération prend la chose qu'il marque
    let mut pas = pas.to_vec();
    let mut demarques = Vec::new();
    for p in pas.iter_mut() {
        match p {
            Pas::Depart(x) if !dans.contains(x.as_str()) => {
                if a.etape(x).is_some_and(|e| !depart_chose(e) && (!e.renvois.is_empty() || transformee(e))) {
                    *x = marquer_depart(a, x, graine);
                }
            }
            Pas::Operation(_, b) => {
                if let Some(c) = a.etape(b).filter(|e| depart_chose(e)).map(|e| e.renvois[0].1.clone()) {
                    demarques.push(std::mem::replace(b, c));
                }
            }
            _ => {}
        }
    }
    let pas = &pas[..];
    for p in pas {
        if let Pas::Operation(x, _) | Pas::Repetition(x) = p {
            if !dans.contains(x) {
                return Err(format!("l'étape {x} n'est pas dans cette chose"));
            }
        }
    }
    // Ce qui utilise la chose, hors d'elle
    let dehors: Vec<(usize, usize)> = a
        .etapes
        .iter()
        .enumerate()
        .filter(|(_, e)| !dans.contains(&e.id))
        .flat_map(|(i, e)| e.renvois.iter().enumerate().filter(|(_, (_, r))| r == haut).map(move |(k, _)| (i, k)))
        .collect();
    let racine = a.racine == haut;
    // L'enveloppe nommée d'une chose (« Chose n ») reste en haut ; les autres
    // enveloppes servent à porter des transformations, et partent si elles ne
    // servent plus
    let garder_haut = enveloppes.iter().any(|x| x == haut) && a.etape(haut).is_some_and(nommee);
    let mut reserve: Vec<String> = enveloppes.iter().filter(|x| !(garder_haut && x.as_str() == haut)).cloned().collect();
    reserve.reverse();
    for e in a.etapes.iter_mut().filter(|e| dans.contains(&e.id)) {
        (e.translation, e.rotation, e.echelle) = ([0.0; 3], [0.0; 3], [1.0; 3]);
    }
    let fixer = |a: &mut Arbre, id: &str, cle: &str, vers: &str| -> Result<(), String> {
        let i = position(a, id)?;
        let e = &mut a.etapes[i];
        match e.renvois.iter_mut().find(|(k, _)| k == cle) {
            Some(r) => r.1 = vers.into(),
            None => e.renvois.push((cle.into(), vers.into())),
        }
        Ok(())
    };
    let mut acc: Option<String> = None;
    // La dernière transformation posée sur l'étape en cours (-1 : aucune), et si
    // cette étape appartient à une autre chose
    let (mut porte, mut etrangere) = (-1i32, false);
    let mut servies: HashSet<String> = HashSet::new();
    for (k, p) in pas.iter().enumerate() {
        match (p, acc.clone()) {
            (Pas::Depart(x), None) if k == 0 => {
                position(a, x)?;
                etrangere = !dans.contains(x);
                acc = Some(x.clone());
            }
            (Pas::Depart(_), _) => return Err("seule la première ligne est un départ".into()),
            (_, None) => return Err("la première ligne doit être un départ (une forme, une chose)".into()),
            (Pas::Operation(o, b), Some(x)) => {
                fixer(a, o, "a", &x)?;
                fixer(a, o, "b", b)?;
                (acc, porte, etrangere) = (Some(o.clone()), -1, false);
            }
            (Pas::Repetition(r), Some(x)) => {
                fixer(a, r, "src", &x)?;
                (acc, porte, etrangere) = (Some(r.clone()), -1, false);
            }
            (Pas::Transformation(g, v), Some(mut x)) => {
                if etrangere || porte >= *g as i32 {
                    let w = match reserve.pop() {
                        Some(w) => w,
                        None => {
                            let w = nouvel_id(a, graine);
                            a.etapes.push(neuve(w.clone(), "union"));
                            w
                        }
                    };
                    let i = position(a, &w)?;
                    let e = &mut a.etapes[i];
                    (e.genre, e.renvois, e.nombres) = ("union".into(), vec![("a".into(), x)], Vec::new());
                    e.nom = libelle("union").into();
                    servies.insert(w.clone());
                    (x, etrangere) = (w, false);
                }
                let i = position(a, &x)?;
                let e = &mut a.etapes[i];
                match g {
                    0 => e.translation = *v,
                    1 => e.rotation = *v,
                    _ => e.echelle = *v,
                }
                porte = *g as i32;
                acc = Some(x);
            }
        }
    }
    let mut nouveau = acc.ok_or("une chose vide")?;
    if garder_haut && nouveau != haut {
        fixer(a, haut, "a", &nouveau)?;
        nouveau = haut.into();
    }
    if nouveau != haut {
        for &(i, k) in &dehors {
            a.etapes[i].renvois[k].1 = nouveau.clone();
        }
        if racine {
            a.racine = nouveau.clone();
        }
        // Le nouveau haut prend le nom de la chose ; une opération qui était en
        // haut prend celui qu'il avait, et aucun nom ne se perd (une primitive
        // garde le sien, une enveloppe n'en a pas à garder)
        let (i, j) = (position(a, haut)?, position(a, &nouveau)?);
        let h = &a.etapes[i];
        if h.renvois.is_empty() || (h.genre == "union" && h.renvois.len() == 1) {
            transmettre_nom(a, haut, &nouveau);
        } else {
            let n = std::mem::take(&mut a.etapes[i].nom);
            a.etapes[i].nom = std::mem::replace(&mut a.etapes[j].nom, n);
        }
    }
    // Les enveloppes qui ne portent plus rien, et les marqueurs qui ne marquent
    // plus rien
    let parties: HashSet<String> = enveloppes.into_iter().filter(|x| !servies.contains(x) && !(garder_haut && x == haut)).collect();
    a.etapes.retain(|e| !parties.contains(&e.id));
    // Après les enveloppes parties : l'une d'elles pouvait contenir un marqueur
    let encore = utilisees(a);
    let parties: HashSet<String> = demarques.into_iter().filter(|x| !encore.contains(x)).collect();
    a.etapes.retain(|e| !parties.contains(&e.id));
    ordonner(a);
    Ok(nouveau)
}
