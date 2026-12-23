//! Les calques : une photo de `Briques/calques` posée dans un plan sous un
//! profil (1.70) ou dans une vue d'axe d'un réseau (1.80), pour tracer
//! dessus. Le calque se cale par deux points et leur distance réelle.

/// Un point du plan, en mm.
pub type P = [f64; 2];

/// Un nombre au plus court, sans « -0 ».
fn nb(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    format!("{x}")
}

/// Une photo de `Briques/calques` posée dans un plan : son centre (mm), sa
/// largeur (mm ; la hauteur suit les proportions de l'image), son angle (degrés,
/// sens direct), son opacité (0 à 1), et si elle est retournée (miroir).
#[derive(Clone, Debug, PartialEq)]
pub struct Calque {
    pub fichier: String,
    pub centre: P,
    pub largeur: f64,
    pub angle: f64,
    pub opacite: f64,
    pub miroir: bool,
}

impl Calque {
    /// Retourne la photo autour de l'axe vertical de son centre : le reflet
    /// exact de ce qu'on voyait, donc l'angle change de signe.
    pub fn retourner(&mut self) {
        self.miroir = !self.miroir;
        self.angle = angle_net(-self.angle);
    }

    /// Les coins d'une image de `w` × `h` pixels posée selon le calque : haut
    /// gauche, haut droit, bas gauche, bas droit (en mm, y vers le haut).
    pub fn coins(&self, w: f64, h: f64) -> [P; 4] {
        let (l, ht) = (self.largeur / 2.0, self.largeur * h / w.max(1.0) / 2.0);
        let (s, c) = self.angle.to_radians().sin_cos();
        let r = |x: f64, y: f64| [self.centre[0] + x * c - y * s, self.centre[1] + x * s + y * c];
        // Retournée : le bord gauche de l'image passe à droite
        let l = if self.miroir { -l } else { l };
        [r(-l, ht), r(l, ht), r(-l, -ht), r(l, -ht)]
    }

    /// Le calque recalé par `r` (voir `Recalage`).
    pub fn caler(&self, r: &Recalage) -> Calque {
        let mut n = self.clone();
        n.largeur *= r.facteur;
        n.centre = r.appliquer(self.centre);
        n.angle = angle_net(n.angle + r.angle.to_degrees());
        n
    }

    /// La ligne `x y largeur angle opacité [miroir] fichier`.
    pub fn ligne(&self) -> String {
        format!("{} {} {} {} {} {}{}", nb(self.centre[0]), nb(self.centre[1]), nb(self.largeur), nb(self.angle), nb(self.opacite), if self.miroir { "miroir " } else { "" }, self.fichier)
    }

    pub fn de_ligne(v: &str) -> Result<Calque, String> {
        let mut it = v.trim().splitn(6, ' ');
        let mut n = [0.0; 5];
        for x in &mut n {
            *x = it.next().and_then(|t| t.parse::<f64>().ok()).filter(|x| x.is_finite()).ok_or("calque : x y largeur angle opacité fichier")?;
        }
        let mut fichier = it.next().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).ok_or("calque sans fichier")?;
        let mut miroir = false;
        if let Some(reste) = fichier.strip_prefix("miroir ").map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            fichier = reste;
            miroir = true;
        }
        if n[2] <= 0.0 {
            return Err("calque : largeur positive attendue".into());
        }
        Ok(Calque { fichier, centre: [n[0], n[1]], largeur: n[2], angle: n[3], opacite: n[4].clamp(0.0, 1.0), miroir })
    }
}

/// Le calage d'un calque : les points `a` et `b` (en mm, tels qu'on les voit
/// sur la photo) distants de `d` mm en réalité. `a` reste en place, tout
/// s'agrandit autour de lui du `facteur` ; avec `horizontale`, tout tourne
/// autour de `a` de l'`angle` (radians, le plus petit) qui met `ab` à
/// l'horizontale ; avec `origine`, `a` vient ensuite sur l'origine.
#[derive(Clone, Copy, Debug)]
pub struct Recalage {
    pub a: P,
    pub facteur: f64,
    pub angle: f64,
    pub origine: bool,
}

impl Recalage {
    pub fn new(a: P, b: P, d: f64, horizontale: bool, origine: bool) -> Result<Recalage, String> {
        let ab = (b[0] - a[0]).hypot(b[1] - a[1]);
        if ab < 1e-9 {
            return Err("les points A et B sont confondus".into());
        }
        if !(d > 0.0 && d.is_finite()) {
            return Err("une distance positive, en mm".into());
        }
        let mut t = 0.0;
        if horizontale {
            t = -(b[1] - a[1]).atan2(b[0] - a[0]);
            if t > std::f64::consts::FRAC_PI_2 {
                t -= std::f64::consts::PI;
            } else if t < -std::f64::consts::FRAC_PI_2 {
                t += std::f64::consts::PI;
            }
        }
        Ok(Recalage { a, facteur: d / ab, angle: t, origine })
    }

    /// Où va le point `q` du plan.
    pub fn appliquer(&self, q: P) -> P {
        let (s, c) = self.angle.sin_cos();
        let v = [(q[0] - self.a[0]) * self.facteur, (q[1] - self.a[1]) * self.facteur];
        let r = [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
        if self.origine { r } else { [self.a[0] + r[0], self.a[1] + r[1]] }
    }
}

/// Un angle ramené dans ]-180, 180].
pub fn angle_net(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

