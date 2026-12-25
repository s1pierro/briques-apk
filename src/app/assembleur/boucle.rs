//! La fermeture d'une boucle (3.80). Dans une cellule Assembleur verrouillée,
//! glisser un slot sur un slot compatible et libre d'une autre classe du même
//! assemblage demande au mécanisme de l'y amener en ne jouant que sur ses
//! liaisons. Le bâti (3.90) ne bouge pas ; les deux slots peuvent bouger, chacun
//! de son côté de la boucle. Un bâti hors de leur composante : le slot visé reste
//! fixe (comme en 3.80).
//!
//! Le graphe, parcouru depuis le bâti, donne le chemin de liaisons du bâti à
//! chacun des deux slots ; leur tronc commun ne joue pas. Chaque degré de liberté
//! de simulation des deux branches est une inconnue ; les poses des deux slots en
//! découlent (chaque articulation tourne ou glisse, autour de son pivot actuel, ce
//! qui pend du côté opposé au bâti). Les inconnues sont cherchées par moindres carrés amortis
//! (Levenberg-Marquardt) depuis la pose actuelle : la solution retenue est celle
//! qui bouge le moins : chaque inconnue pèse le déplacement des centres de toutes
//! les briques qu'elle entraîne (3.80.2 : tourner le cadre autour d'un pivot
//! voisin du slot attrapé emporte aussi la roue avant, à plus d'un mètre) ; le
//! calcul va
//! jusqu'à ce qu'il ne s'améliore plus, puis la tolérance est jugée. Les bornes
//! des degrés de liberté sont tenues.
//!
//! Sous la tolérance, les briques prennent leur nouvelle pose, les deux slots
//! coïncident et le graphe, recalculé, compte la nouvelle liaison : la boucle est
//! fermée (rien d'autre n'est enregistré, les jonctions étant les slots qui
//! coïncident). Sinon rien ne bouge, et l'avis dit l'écart qui reste.

use super::*;

/// La fermeture réussit sous cet écart de position (unités : 0,5 mm), et d'axe
/// (radians : 0,3°).
const TOLERANCE: f64 = 0.005;
const TOLERANCE_AXE: f64 = 0.005;
const ITERATIONS: usize = 300;

/// Une articulation du chemin, du côté fixe vers le côté attrapé.
struct Articulation {
    nom: String,
    /// Le repère du slot du côté fixe, autour duquel elle joue.
    pivot: Pose,
    regl: Reglage,
    /// Sa valeur actuelle (degrés ou unités).
    depart: f64,
    /// Les rangs d'instance qu'elle entraîne.
    mobiles: Vec<usize>,
    /// Le déplacement quadratique des briques entraînées pour une unité de la
    /// valeur.
    poids: f64,
}

impl Articulation {
    /// Le déplacement rigide de cette articulation jouée de `x`.
    fn mouvement(&self, x: f64) -> Pose {
        let a = norme(slots::tourner(self.pivot.1, self.regl.axe));
        match self.regl.jeu {
            Jeu::Rotation => {
                let q = autour(a, x);
                let t = slots::tourner(q, self.pivot.0);
                (std::array::from_fn(|i| self.pivot.0[i] - t[i]), q)
            }
            Jeu::Translation => (a.map(|c| c * x), slots::DROIT),
        }
    }

    /// Bornée : une translation, ou une rotation aux bornes données.
    fn bornee(&self) -> bool {
        self.regl.jeu == Jeu::Translation || self.regl.lo > -180.0 || self.regl.hi < 180.0
    }

    fn borner(&self, x: f64) -> f64 {
        if self.bornee() {
            (self.depart + x).clamp(self.regl.lo, self.regl.hi) - self.depart
        } else {
            x
        }
    }
}

/// Ce que la liaison de fermeture laisse libre entre les deux slots.
struct Contrainte {
    /// Les axes de translation (repère du slot visé) et leur course : l'écart le
    /// long de l'axe en est libre, au-delà il compte (3.90.1 ; dans les deux sens,
    /// comme à la détection, le signe dépendant du slot attrapé).
    glisse: Vec<([f64; 3], f64)>,
    /// L'axe de rotation (repère du slot visé), et le sens retenu ; rien pour une
    /// orientation entière, `rotule` pour aucune.
    axe: Option<([f64; 3], f64)>,
    rotule: bool,
    /// Pour une orientation entière : le slot visé, retourné d'un demi-tour.
    retourne: bool,
}

fn scal(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// La pose `p` déplacée par les articulations du chemin (de la dernière, côté
/// attrapé, à la première) qui entraînent `inst`.
fn deplacer(arts: &[Articulation], x: &[f64], inst: usize, p: Pose) -> Pose {
    let mut p = p;
    for (a, v) in arts.iter().zip(x).rev() {
        if a.mobiles.contains(&inst) {
            p = composer(a.mouvement(*v), p);
        }
    }
    p
}

/// L'écart entre le slot attrapé (pose `a`) et le slot visé (`b`) : trois
/// composantes de position (unités), trois d'orientation (radians environ).
fn ecart(c: &Contrainte, a: Pose, b: Pose) -> [f64; 6] {
    let mut d: [f64; 3] = std::array::from_fn(|i| a.0[i] - b.0[i]);
    for (t, course) in &c.glisse {
        let w = norme(slots::tourner(b.1, *t));
        let k = scal(d, w);
        let exces = if k.abs() > *course { k - course * k.signum() } else { 0.0 };
        d = std::array::from_fn(|i| d[i] - w[i] * (k - exces));
    }
    let o: [f64; 3] = if c.rotule {
        [0.0; 3]
    } else if let Some((u, s)) = c.axe {
        let (ua, ub) = (slots::tourner(a.1, u), slots::tourner(b.1, u));
        std::array::from_fn(|i| ua[i] - s * ub[i])
    } else {
        let qb = if c.retourne { slots::produit(b.1, autour([1.0, 0.0, 0.0], 180.0)) } else { b.1 };
        let mut q = unite(slots::produit(inverse(qb), a.1));
        if q[3] < 0.0 {
            q = q.map(|x| -x);
        }
        [2.0 * q[0], 2.0 * q[1], 2.0 * q[2]]
    };
    [d[0], d[1], d[2], o[0], o[1], o[2]]
}

fn normes(e: &[f64; 6]) -> (f64, f64) {
    ((e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt(), (e[3] * e[3] + e[4] * e[4] + e[5] * e[5]).sqrt())
}

/// Résout le système 6×6 `m z = v` (Gauss, pivot partiel).
fn resoudre(mut m: [[f64; 6]; 6], mut v: [f64; 6]) -> Option<[f64; 6]> {
    for c in 0..6 {
        let p = (c..6).max_by(|a, b| m[*a][c].abs().total_cmp(&m[*b][c].abs()))?;
        if m[p][c].abs() < 1e-14 {
            return None;
        }
        m.swap(c, p);
        v.swap(c, p);
        for l in c + 1..6 {
            let f = m[l][c] / m[c][c];
            for k in c..6 {
                m[l][k] -= f * m[c][k];
            }
            v[l] -= f * v[c];
        }
    }
    let mut z = [0.0; 6];
    for c in (0..6).rev() {
        let s: f64 = (c + 1..6).map(|k| m[c][k] * z[k]).sum();
        z[c] = (v[c] - s) / m[c][c];
    }
    Some(z)
}

impl App {
    /// Ferme la boucle du verse `vi` (verrouillé) : le slot `sa` de l'instance `ia`
    /// sur le slot `sb` de l'instance `ib`. L'avis à montrer, ou pourquoi rien ne
    /// bouge.
    pub(in crate::app) fn fermer_boucle(&mut self, vi: usize, ia: usize, sa: &str, ib: usize, sb: &str) -> Result<String, String> {
        let v = self.verses.get(vi).ok_or("verse introuvable")?;
        let g = v.graphe.clone().ok_or("pas de graphe : la cellule doit être verrouillée, ses briques prêtes")?;
        let pieces = self.pieces(v);
        let slot = |inst: usize, id: &str| pieces.iter().find(|p| p.inst == Some(inst)).and_then(|p| p.slots().into_iter().find(|s| s.0 == id)).map(|s| (s.1, s.2));
        let (ta, pa) = slot(ia, sa).ok_or(format!("pas de slot {sa} sur la brique {}", ia + 1))?;
        let (tb, pb) = slot(ib, sb).ok_or(format!("pas de slot {sb} sur la brique {}", ib + 1))?;
        let l = self.liaison_entre(&ta, &tb).ok_or("aucune liaison de la méca ne relie ces deux types de slots")?;
        let nom_liaison = l.nom.clone();
        if distance(pa.0, pb.0) < TOLERANCE {
            return Err("Ces deux slots coïncident déjà : la boucle est fermée.".into());
        }
        // Libres : aucun autre slot ne les occupe
        let occupe = |inst: usize, id: &str, p: [f64; 3]| pieces.iter().flat_map(|q| q.slots().into_iter().map(move |s| (q.inst, s))).any(|(qi, s)| !(qi == Some(inst) && s.0 == id) && distance(s.2 .0, p) < COINCIDENCE);
        if occupe(ia, sa, pa.0) {
            return Err(format!("Le slot attrapé ({sa}) est déjà pris par une autre brique."));
        }
        if occupe(ib, sb, pb.0) {
            return Err(format!("Le slot visé ({sb}) est déjà pris par une autre brique."));
        }
        let classe = |inst: usize| g.classes.iter().position(|c| c.contains(&inst));
        let (ca, cb) = (classe(ia).ok_or("brique hors du graphe")?, classe(ib).ok_or("brique hors du graphe")?);
        if ca == cb {
            return Err("Ces deux slots sont dans la même classe : aucune liaison ne les rapproche.".into());
        }
        // Le parcours du graphe depuis une classe : pour chaque classe atteinte,
        // la liaison et la classe d'où l'on vient
        let parcourir = |depart: usize| {
            let mut venue: Vec<Option<(usize, usize)>> = vec![None; g.classes.len()];
            let mut vues = vec![false; g.classes.len()];
            vues[depart] = true;
            let mut file = std::collections::VecDeque::from([depart]);
            while let Some(c) = file.pop_front() {
                for (k, e) in g.aretes.iter().enumerate() {
                    let s = if e.a == c { e.b } else if e.b == c { e.a } else { continue };
                    if !vues[s] {
                        vues[s] = true;
                        venue[s] = Some((k, c));
                        file.push_back(s);
                    }
                }
            }
            (venue, vues)
        };
        // Le bâti, s'il est relié aux deux classes ; sinon la classe visée
        let bati = self.bati(vi).map(|x| x.0).unwrap_or(cb);
        let (venue, vues) = parcourir(bati);
        let (racine, venue, vues) = if vues[ca] && vues[cb] { (bati, venue, vues) } else {
            let (v, w) = parcourir(cb);
            (cb, v, w)
        };
        if !vues[ca] {
            return Err("Ces deux classes ne sont reliées par aucune liaison : pas de boucle à fermer.".into());
        }
        // Les deux branches, de la racine vers chaque classe, sans leur tronc commun
        let branche = |c0: usize| {
            let mut b = Vec::new();
            let mut c = c0;
            while let Some((k, avant)) = venue[c] {
                b.push((k, avant, c));
                c = avant;
            }
            b.reverse();
            b
        };
        let (mut ba, mut bb) = (branche(ca), branche(cb));
        let tronc = ba.iter().zip(&bb).take_while(|(x, y)| x.0 == y.0).count();
        ba.drain(..tronc);
        bb.drain(..tronc);
        let chemin: Vec<(usize, usize, usize)> = ba.into_iter().chain(bb).collect();
        if chemin.is_empty() {
            return Err("Aucune liaison ne sépare ces deux slots du bâti.".into());
        }
        // Les articulations : pivot du côté fixe, ce qu'elles entraînent
        let cadre = |(inst, slot): &(usize, String)| pieces.iter().find(|p| p.inst == Some(*inst)).and_then(|p| p.slots().into_iter().find(|x| x.0 == *slot)).map(|x| (x.1, x.2));
        let mut arts: Vec<Articulation> = Vec::new();
        for &(k, avant, apres) in &chemin {
            let e = &g.aretes[k];
            let (fixe, mien) = if e.a == avant { (&e.bout_a, &e.bout_b) } else { (&e.bout_b, &e.bout_a) };
            let ((t1, pivot), (t2, mien)) = (cadre(fixe).ok_or("slot introuvable")?, cadre(mien).ok_or("slot introuvable")?);
            let li = self.liaison_entre(&t1, &t2).ok_or("liaison introuvable")?;
            // Ce qui pend du côté opposé à la racine, sans franchir cette liaison
            let mut pend = vec![false; g.classes.len()];
            pend[apres] = true;
            let mut file = vec![apres];
            while let Some(c) = file.pop() {
                for (j, x) in g.aretes.iter().enumerate() {
                    let s = if x.a == c { x.b } else if x.b == c { x.a } else { continue };
                    if j != k && !pend[s] {
                        pend[s] = true;
                        file.push(s);
                    }
                }
            }
            if pend[avant] {
                return Err(format!("La liaison {} ({} – {}) est déjà prise dans une boucle : la fermeture par ce chemin n'est pas encore possible.", e.liaison, avant + 1, apres + 1));
            }
            let mobiles: Vec<usize> = (0..g.classes.len()).filter(|c| pend[*c]).flat_map(|c| g.classes[c].iter().copied()).collect();
            // Les centres des briques entraînées (la pose d'une pièce est le centre
            // de son maillage recentré)
            let centres: Vec<[f64; 3]> = pieces.iter().filter(|p| p.inst.is_some_and(|i| mobiles.contains(&i))).map(|p| p.pose.0).collect();
            for r in reglages(&li.ddl, true) {
                let depart = valeur(mien, pivot, &r);
                let poids = match r.jeu {
                    Jeu::Translation => (centres.len().max(1) as f64).sqrt(),
                    Jeu::Rotation => {
                        // Σ des bras de levier au carré, plus un rayon propre de
                        // 0,1 par brique (une brique qui tourne sur elle-même bouge)
                        let a = norme(slots::tourner(pivot.1, r.axe));
                        let somme: f64 = centres
                            .iter()
                            .map(|c| {
                                let d: [f64; 3] = std::array::from_fn(|i| c[i] - pivot.0[i]);
                                let k = scal(d, a);
                                (scal(d, d) - k * k).max(0.0) + 0.01
                            })
                            .sum();
                        somme.max(0.01).sqrt() * std::f64::consts::PI / 180.0
                    }
                };
                arts.push(Articulation { nom: e.liaison.clone(), pivot, regl: r, depart, mobiles: mobiles.clone(), poids });
            }
        }
        if arts.is_empty() {
            return Err("Les liaisons du chemin n'ont aucun degré de liberté de simulation.".into());
        }
        // Ce que la liaison de fermeture laisse libre
        let axes: Vec<(String, [f64; 3])> = l.ddl.iter().map(|d| (d.genre.clone(), norme(d.axe.map(|x| x as f64)))).collect();
        let glisse: Vec<([f64; 3], f64)> = l.ddl.iter().filter(|d| d.genre == "translation" || d.genre == "cylindrical").map(|d| (norme(d.axe.map(|x| x as f64)), course(d))).collect();
        let rotule = axes.iter().any(|(g, _)| g == "ball");
        let axe = axes.iter().find(|(g, _)| g == "rotation" || g == "cylindrical").map(|(_, u)| {
            let s = if scal(slots::tourner(pa.1, *u), slots::tourner(pb.1, *u)) < 0.0 { -1.0 } else { 1.0 };
            (*u, s)
        });
        let mut c = Contrainte { glisse, axe, rotule, retourne: false };
        if c.axe.is_none() && !c.rotule && deux_sens(&l.ddl_assemblage) {
            let droit = normes(&ecart(&c, pa, pb)).1;
            c.retourne = true;
            if normes(&ecart(&c, pa, pb)).1 > droit {
                c.retourne = false;
            }
        }
        // Moindres carrés amortis, dans les inconnues pesées y = poids · x
        let n = arts.len();
        let mesure = |x: &[f64]| ecart(&c, deplacer(&arts, x, ia, pa), deplacer(&arts, x, ib, pb));
        let cout = |e: &[f64; 6]| e.iter().map(|v| v * v).sum::<f64>();
        let mut x = vec![0.0; n];
        let mut e = mesure(&x);
        let mut lambda = 1e-3;
        for _ in 0..ITERATIONS {
            if cout(&e) < 1e-20 {
                break;
            }
            let h = 1e-7;
            let jac: Vec<[f64; 6]> = (0..n)
                .map(|j| {
                    let mut y = x.clone();
                    y[j] += h / arts[j].poids;
                    let f = mesure(&y);
                    std::array::from_fn(|i| (f[i] - e[i]) / h)
                })
                .collect();
            let mut avance = false;
            for _ in 0..12 {
                let mut m = [[0.0; 6]; 6];
                for (i, ligne) in m.iter_mut().enumerate() {
                    for (k, case) in ligne.iter_mut().enumerate() {
                        *case = jac.iter().map(|col| col[i] * col[k]).sum::<f64>() + if i == k { lambda } else { 0.0 };
                    }
                }
                let Some(z) = resoudre(m, e.map(|v| -v)) else {
                    lambda *= 10.0;
                    continue;
                };
                let mut dy: Vec<f64> = jac.iter().map(|col| (0..6).map(|i| col[i] * z[i]).sum()).collect();
                // Un pas d'au plus 0,5 unité de déplacement pesé
                let l = dy.iter().map(|v| v * v).sum::<f64>().sqrt();
                if l > 0.5 {
                    dy.iter_mut().for_each(|v| *v *= 0.5 / l);
                }
                let essai: Vec<f64> = (0..n).map(|j| arts[j].borner(x[j] + dy[j] / arts[j].poids)).collect();
                let f = mesure(&essai);
                if cout(&f) < cout(&e) {
                    // Un gain négligeable : le calcul ne s'améliore plus
                    avance = cout(&e) - cout(&f) > 1e-14 * cout(&e).max(1e-20);
                    (x, e) = (essai, f);
                    lambda = (lambda * 0.3).max(1e-12);
                    break;
                }
                lambda *= 10.0;
            }
            if !avance {
                break;
            }
        }
        let (dp, da) = normes(&e);
        if dp >= TOLERANCE || da >= TOLERANCE_AXE {
            let mut s = format!("La boucle ne se ferme pas : il reste {} mm", fr((dp * 1000.0).round() / 10.0));
            if da >= TOLERANCE_AXE {
                s += &format!(" et {}° entre les axes", fr((da.to_degrees() * 10.0).round() / 10.0));
            }
            return Err(s + " (les liaisons du chemin, dans leurs bornes, ne vont pas plus loin). Rien n'a bougé.");
        }
        // Les nouvelles poses
        let nouvelles: Vec<(usize, Pose)> = pieces.iter().filter_map(|p| p.inst.map(|i| (i, p.pose))).filter(|(i, _)| arts.iter().any(|a| a.mobiles.contains(i))).map(|(i, p)| (i, deplacer(&arts, &x, i, p))).collect();
        // Ce qui a joué, au dixième (de degré ou de millimètre) : ce qui s'arrondit
        // à zéro ne se dit pas
        let jeux: Vec<String> = arts
            .iter()
            .zip(&x)
            .filter_map(|(a, v)| {
                let (r, unite) = match a.regl.jeu {
                    Jeu::Rotation => ((v * 10.0).round() / 10.0, "°"),
                    Jeu::Translation => ((v * 1000.0).round() / 10.0, " mm"),
                };
                (r != 0.0).then(|| format!("{} {}{}{unite}", a.nom, if r > 0.0 { "+" } else { "" }, fr(r)))
            })
            .collect();
        for (i, p) in nouvelles {
            self.placer(vi, i, p)?;
        }
        self.brouillon_a_ecrire = None;
        self.ecrire_brouillon(vi)?;
        // Le graphe, recalculé, compte la nouvelle liaison
        self.verses[vi].graphe = None;
        self.classe_choisie.remove(&vi);
        self.liaison_choisie.remove(&vi);
        let jeux = if jeux.is_empty() { "aucune liaison n'a eu à jouer".to_string() } else { jeux.join(", ") };
        Ok(format!("Boucle fermée : slot {sa} sur slot {sb} ({nom_liaison}), bâti classe {} ; {jeux}.", racine + 1))
    }

    /// Pilote : graphe-fermer <n> <slot> <n> <slot>, dans le verse de la cellule
    /// active (verrouillée).
    pub(in crate::app) fn piloter_fermeture(&mut self, m: &[String]) -> Result<String, String> {
        const USAGE: &str = "graphe-fermer <brique n> <slot> <brique n> <slot>";
        if !self.verrouillee(self.active) {
            return Err("la cellule active doit être une cellule Assembleur verrouillée".into());
        }
        let vi = self.cellules.get(&self.active).map(|c| c.verse).ok_or("pas de cellule active")?;
        let n = |i: usize| m.get(i).and_then(|x| x.parse::<usize>().ok()).filter(|n| *n >= 1).map(|n| n - 1).ok_or(USAGE.to_string());
        let s = |i: usize| m.get(i).cloned().ok_or(USAGE.to_string());
        let (ia, sa, ib, sb) = (n(1)?, s(2)?, n(3)?, s(4)?);
        self.fermer_boucle(vi, ia, &sa, ib, &sb)
    }

    /// Le slot visé d'une fermeture : sous le doigt (x, y) de la cellule
    /// verrouillée `f` (rectangle `r`), le slot compatible et libre le plus proche
    /// sur une brique d'une autre classe que celle du slot attrapé.
    fn viser_fermeture(&self, prise: &Prise, f: CelluleId, r: Rect, x: f32, y: f32) -> Option<(usize, String)> {
        let cel = self.cellules.get(&f)?;
        let v = self.verses.get(cel.verse)?;
        let g = v.graphe.as_ref()?;
        let ia = prise.inst?;
        let ca = g.classes.iter().position(|c| c.contains(&ia))?;
        let pieces = self.pieces(v);
        let (o, d) = rayon(&cel.cam, r, x, y);
        let (i, point) = toucher(&pieces, None, o, d)?;
        let ib = pieces[i].inst?;
        if g.classes.get(ca).is_some_and(|c| c.contains(&ib)) {
            return None;
        }
        let tous: Vec<(Option<usize>, String, [f64; 3])> = pieces.iter().flat_map(|p| p.slots().into_iter().map(move |s| (p.inst, s.0, s.2 .0))).collect();
        let libre = |id: &str, p: [f64; 3]| !tous.iter().any(|(qi, s, q)| !(*qi == Some(ib) && s == id) && distance(*q, p) < COINCIDENCE);
        pieces[i]
            .slots()
            .into_iter()
            .filter(|(id, t, s)| self.liaison_entre(&prise.type_id, t).is_some() && libre(id, s.0))
            .min_by(|a, b| distance(a.2 .0, point).total_cmp(&distance(b.2 .0, point)))
            .map(|(id, _, _)| (ib, id))
    }

    /// Le lâcher d'un slot dans sa propre cellule verrouillée : la fermeture d'une
    /// boucle, ou pourquoi rien ne bouge.
    pub(super) fn lacher_fermeture(&mut self, prise: &Prise, f: CelluleId, r: Rect, x: f32, y: f32) -> String {
        let Some(ia) = prise.inst else { return "Une brique seule ne ferme pas de boucle.".into() };
        match self.viser_fermeture(prise, f, r, x, y) {
            Some((ib, sb)) => self.fermer_boucle(prise.verse, ia, &prise.slot.clone(), ib, &sb).unwrap_or_else(|e| e),
            None => "Rien à fermer : lâcher le slot sur un slot compatible et libre d'une brique d'une autre classe.".into(),
        }
    }
}
