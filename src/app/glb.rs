//! L'export d'une construction en GLB (6.20) : une armature déduite du graphe
//! des classes d'équivalence. Un os par classe, le bâti à la racine, les autres
//! enchaînés par les liaisons du bâti vers l'extérieur, chacun posé sur le pivot
//! de sa liaison (repère du slot : les axes des degrés de liberté y sont
//! donnés). Une liaison qui ferme une boucle n'est pas un lien de parenté : elle
//! est notée parmi les fermetures. Chaque sommet suit en entier l'os de sa
//! classe (peau rigide). En mètres (une unité de Briques = 10 cm), Y en haut.

use super::*;
use crate::glb;

/// Mètres par unité de Briques.
const VERS_M: f64 = 0.1;

fn f3(v: [f64; 3]) -> [f32; 3] {
    v.map(|x| x as f32)
}

fn f4(q: crate::slots::Quat) -> [f32; 4] {
    q.map(|x| x as f32)
}

fn conj(q: crate::slots::Quat) -> crate::slots::Quat {
    let q = slots::normer(q);
    [-q[0], -q[1], -q[2], q[3]]
}

impl App {
    /// Écrit la construction du verse `vi` en GLB dans Briques/export, ses
    /// briques au niveau de détail `niveau` (le niveau 0 : celui de l'Assembleur ;
    /// un niveau absent du cache se replie sur lui).
    pub(super) fn exporter_glb(&self, vi: usize, niveau: usize) -> Result<String, String> {
        if niveau > 3 {
            return Err("niveau de détail de 0 à 3".into());
        }
        let dossier = self.dossier.clone().ok_or("pas de dossier Briques")?;
        let v = self.verses.get(vi).ok_or("pas de verse")?;
        let g = v.graphe.clone().ok_or(format!("pas de graphe pour « {} » : verrouiller une de ses cellules Assembleur", v.nom))?;
        let k = v.assemblage.clone();
        let pieces = self.pieces(v);
        if pieces.len() != k.instances.len() || pieces.is_empty() {
            return Err("toutes les briques ne sont pas encore dessinées".into());
        }
        let (bati, _) = self.bati(vi).ok_or("pas de bâti")?;
        // L'arbre : du bâti, en largeur, par les liaisons ; une composante non
        // reliée a sa propre racine
        let nc = g.classes.len();
        let mut parent: Vec<Option<(usize, usize)>> = vec![None; nc];
        let mut vu = vec![false; nc];
        let mut ordre = Vec::new();
        let mut dans_arbre = vec![false; g.aretes.len()];
        for depart in std::iter::once(bati).chain(0..nc) {
            if vu[depart] {
                continue;
            }
            vu[depart] = true;
            let mut file = std::collections::VecDeque::from([depart]);
            while let Some(c) = file.pop_front() {
                ordre.push(c);
                for (ie, e) in g.aretes.iter().enumerate() {
                    let autre = if e.a == c { e.b } else if e.b == c { e.a } else { continue };
                    if !vu[autre] {
                        vu[autre] = true;
                        parent[autre] = Some((c, ie));
                        dans_arbre[ie] = true;
                        file.push_back(autre);
                    }
                }
            }
        }
        let mut os_de = vec![0usize; nc];
        for (i, c) in ordre.iter().enumerate() {
            os_de[*c] = i;
        }
        // La pose dans le monde de chaque os : le pivot de sa liaison au parent ;
        // une racine à l'origine
        let monde = |c: usize| -> ([f64; 3], crate::slots::Quat) {
            match parent[c] {
                Some((_, ie)) => (g.aretes[ie].pivot, slots::normer(g.aretes[ie].repere)),
                None => ([0.0; 3], slots::DROIT),
            }
        };
        let liaison = |nom: &str| k.liaisons.iter().find(|l| l.nom == nom).cloned().or_else(|| self.meca_vue().and_then(|m| m.liaisons.iter().find(|l| l.nom == nom).cloned()));
        // Les degrés de liberté d'une liaison, en JSON (axes dans le repère du pivot)
        let degres = |nom: &str| -> String {
            let Some(l) = liaison(nom) else { return "[]".into() };
            let d: Vec<String> = l
                .ddl
                .iter()
                .map(|d| {
                    // Les bornes d'une translation (ou d'un pivot glissant) en mètres,
                    // d'une rotation en degrés
                    let k = if d.genre == "rotation" { 1.0 } else { VERS_M as f32 };
                    let opt = |x: Option<f32>, m: f32| x.map_or("null".into(), |x| glb::nombre(x * m));
                    format!("{{\"genre\":{},\"axe\":{},\"min\":{},\"max\":{},\"pas\":{},\"amortissement\":{}}}", glb::texte(&d.genre), glb::liste(&d.axe), opt(d.min, k), opt(d.max, k), opt(d.pas, k), opt(d.amortissement, 1.0))
                })
                .collect();
            format!("[{}]", d.join(","))
        };
        let noms_classe = |c: usize| self.briques_de(vi, &g.classes[c]);
        let mut os = Vec::new();
        for &c in &ordre {
            let (tc, qc) = monde(c);
            let (translation, rotation) = match parent[c] {
                Some((p, _)) => {
                    let (tp, qp) = monde(p);
                    let ip = conj(qp);
                    (slots::tourner(ip, std::array::from_fn(|i| tc[i] - tp[i])), slots::normer(slots::produit(ip, qc)))
                }
                None => (tc, qc),
            };
            let briques: Vec<String> = noms_classe(c).iter().map(|x| glb::texte(x)).collect();
            let mut extras = format!("{{\"classe\":{},\"briques\":[{}]", c + 1, briques.join(","));
            match parent[c] {
                Some((_, ie)) => {
                    let e = &g.aretes[ie];
                    extras += &format!(",\"liaison\":{{\"nom\":{},\"genre\":{},\"ddl\":{},\"coaxiales\":{},\"degres\":{}}}", glb::texte(&e.liaison), glb::texte(&e.genre), e.f, e.n, degres(&e.liaison));
                }
                None if c == bati => extras += ",\"bati\":true",
                None => {}
            }
            extras.push('}');
            let premiere = noms_classe(c).first().cloned().unwrap_or_default();
            os.push(glb::Os {
                nom: format!("classe {} · {premiere}", c + 1),
                parent: parent[c].map(|(p, _)| os_de[p]),
                translation: f3(translation.map(|x| x * VERS_M)),
                rotation: f4(rotation),
                monde: (f3(tc.map(|x| x * VERS_M)), f4(qc)),
                extras,
            });
        }
        // Les liaisons qui ferment une boucle
        let fermetures: Vec<String> = g
            .aretes
            .iter()
            .enumerate()
            .filter(|(ie, _)| !dans_arbre[*ie])
            .map(|(_, e)| {
                format!(
                    "{{\"os_a\":{},\"os_b\":{},\"liaison\":{},\"genre\":{},\"ddl\":{},\"pivot\":{},\"rotation\":{},\"degres\":{}}}",
                    os_de[e.a],
                    os_de[e.b],
                    glb::texte(&e.liaison),
                    glb::texte(&e.genre),
                    e.f,
                    glb::liste(&f3(e.pivot.map(|x| x * VERS_M))),
                    glb::liste(&f4(slots::normer(e.repere))),
                    degres(&e.liaison)
                )
            })
            .collect();
        // La géométrie : chaque brique dans le monde, ses triangles rangés par
        // matériau
        let classe_de = |inst: usize| g.classes.iter().position(|c| c.contains(&inst)).unwrap_or(bati);
        let mut materiaux: Vec<(glb::Materiau, (String, [u8; 3], i32))> = Vec::new();
        let mut primitives: Vec<glb::Primitive> = Vec::new();
        let mut repli: Vec<String> = Vec::new();
        let mut triangles = 0usize;
        for p in &pieces {
            let b = p.brique;
            let palette = self.palette_rendu(b);
            let noms = b.csg.as_ref().map(crate::modele::aspects_de).unwrap_or_default();
            let m: Arc<csg::Maillage> = if niveau == 0 {
                p.m.clone()
            } else {
                match crate::lod::lire(&crate::lod::chemin(&dossier, &b.id, niveau), &crate::lod::empreinte(b, niveau)) {
                    Some(lu) => {
                        let aspects: Vec<u16> = lu.aspects.iter().map(|a| noms.iter().position(|x| x == a).map_or(0, |k| k as u16 + 1)).collect();
                        Arc::new(csg::maillage_de(&lu.sommets, &lu.triangles, &aspects, &palette, Some(p.m.decalage)))
                    }
                    None => {
                        if !repli.contains(&b.nom) {
                            repli.push(b.nom.clone());
                        }
                        p.m.clone()
                    }
                }
            };
            let o = os_de[classe_de(p.inst.unwrap_or(0))] as u16;
            let (t, q) = p.pose;
            for (ti, tri) in m.sommets.chunks_exact(33).enumerate() {
                let a = m.aspects.get(ti).copied().unwrap_or(0);
                let (couleur, brillance) = palette.teinte(a);
                let id = if a == 0 { b.aspect.clone() } else { noms.get(a as usize - 1).cloned().unwrap_or_default() };
                let nom = self.aspect_de(&id).map_or("neutre".to_string(), |x| x.nom.clone());
                let cle = (nom.clone(), couleur.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8), brillance.map_or(-1, |x| (x * 100.0).round() as i32));
                let mi = match materiaux.iter().position(|(_, c)| *c == cle) {
                    Some(i) => i,
                    None => {
                        let rugosite = brillance.map_or(0.8, |x| (1.0 - 0.85 * x.clamp(0.0, 1.0)).max(0.05));
                        materiaux.push((glb::Materiau { nom, couleur, rugosite }, cle));
                        primitives.push(glb::Primitive { materiau: materiaux.len() - 1, positions: Vec::new(), normales: Vec::new(), os: Vec::new() });
                        materiaux.len() - 1
                    }
                };
                let pr = &mut primitives[mi];
                for s in tri.chunks_exact(11) {
                    let l = [s[0] as f64, s[1] as f64, s[2] as f64];
                    let w = slots::tourner(q, l);
                    pr.positions.push(f3(std::array::from_fn(|i| (t[i] + w[i]) * VERS_M)));
                    pr.normales.push(f3(slots::tourner(q, [s[3] as f64, s[4] as f64, s[5] as f64])));
                    pr.os.push(o);
                }
                triangles += 1;
            }
        }
        let (mr, _) = g.reelle;
        let extras = format!(
            "{{\"briques\":{{\"construction\":{},\"id\":{},\"bati\":{},\"mobilite\":{mr},\"niveau\":{niveau},\"unites\":{{\"longueur\":\"m\",\"rotation\":\"degres\"}},\"fermetures\":[{}]}}}}",
            glb::texte(&k.nom),
            glb::texte(&k.id),
            os_de[bati],
            fermetures.join(",")
        );
        let scene = glb::Scene { nom: k.nom.clone(), os, materiaux: materiaux.into_iter().map(|(m, _)| m).collect(), primitives, extras };
        let octets = glb::ecrire(&scene);
        // Le fichier : Briques/export/<nom>.glb, sans rien écraser
        let base = k.nom.split(|x: char| !(x.is_alphanumeric() || x == '_')).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
        let base = if base.is_empty() { "construction".to_string() } else { base };
        let d = dossier.join("export");
        std::fs::create_dir_all(&d).map_err(|e| format!("dossier {} ({e})", d.display()))?;
        let mut nom = format!("{base}.glb");
        let mut n = 2;
        while d.join(&nom).exists() {
            nom = format!("{base}-{n}.glb");
            n += 1;
        }
        std::fs::write(d.join(&nom), &octets).map_err(|e| format!("écriture de {nom} impossible ({e})"))?;
        let mut msg = format!("Exporté : Briques/export/{nom} ({} os, {triangles} triangles, niveau {niveau}, {:.1} Mo)", scene.os.len(), octets.len() as f64 / 1e6);
        if !fermetures.is_empty() {
            msg += &format!(", {} fermeture{} de boucle", fermetures.len(), if fermetures.len() > 1 { "s" } else { "" });
        }
        msg.push('.');
        if !repli.is_empty() {
            msg += &format!(" Niveau {niveau} absent du cache, niveau 0 pris pour : {}.", repli.join(", "));
        }
        Ok(msg)
    }
}
