# Le format interne de Briques (projet, version 1)

Briques travaille sur son propre stockage, et seulement sur lui. Ses notions
(briques CSG, slots, méca, constructions) viennent de rBang, qui reste un
exemple pour leurs traitements ; depuis la 0.39, Briques n'importe plus ses
exports et ses fichiers ne disent plus d'où vient un objet.

## Rangement

Un fichier par objet, nommé par son id (stable, sans espace) ; le nom lisible
est dans le fichier. Le catalogue est le contenu des dossiers.

    /sdcard/Briques/
      espace.txt                     pavage, verses, cellules (existe déjà)
      briques/<id>.brique            br-51a69db.brique
      meca/slots/<id>.slot           st-hvq44gj.slot
      meca/liaisons/<id>.liaison     li-qdbuh7g.liaison
      constructions/<id>.construction
      aspects/<id>.aspect            as-usine.aspect
      palette.txt                    les couleurs de sélection rapide
      procedures/<id>.procedure      vis-iso.procedure
      profils/<id>.profil            pf-cercle.profil

## Syntaxe commune

Texte UTF-8, comme espace.txt :

- `# …` commentaire, lignes vides ignorées ;
- `cle = valeur` ; une clé peut se répéter quand l'ordre compte (`paire`) ;
- `[genre id]` ouvre une section ; une section imbriquée nomme son chemin :
  `[slot sl-x]` dans une brique, `[brique br-y slot sl-x]` dans une
  construction ; une section sans id se répète dans l'ordre (`[ddl]`) ;
- vecteurs : nombres séparés par des espaces ; booléens `oui` / `non` ;
  valeur absente : clé sans valeur (`min =`) ;
- première ligne utile : `format = briques-<genre> 1` ; un lecteur refuse une
  version plus récente que la sienne et ignore les clés inconnues ;
- `modifiee` : quand l'objet a changé pour la dernière fois (date ISO).
- `origine` (brique) : pour une copie enregistrée depuis le modeleur, l'id de
  la brique copiée.
- une ligne `source` des fichiers d'avant la 0.39 est ignorée, et effacée au
  premier lancement.

## Brique

    format = briques-brique 1
    id = br-51a69db
    nom = system plate 1x2
    famille = system
    sous_famille =
    aspect = as-9e0000
    forme = system plate 1x2 v3
    modifiee = 2026-12-18T00:52:41.193Z
    racine = smn6g64yl

    [slot sl-y35vuzi]
    type = st-hvq44gj
    position = 0 0.2 0
    quaternion = -0.5 0.5 0.5 0.5
    repetition = 2 1 0 0

    [etape step-umo5n0o]
    genre = cylinder
    nom = Cylindre
    r = 0.3
    h = 0.22
    segs = 64
    deplacer = 0 0 0.29
    tourner = -90 0 0
    echelle = 1 1 1
    visible = non

    [etape step-wn61h9e]
    genre = intersect
    nom = system plot
    a = step-umo5n0o
    b = step-9sqg65o

Un slot est placé dans le repère CSG de la brique (celui des étapes),
orienté par son quaternion (x y z w). Chaque `repetition = n dx dy dz` (les
`repeats` de rBang) le recopie n fois au pas (dx, dy, dz) ; plusieurs
répétitions font une grille (2 × 2 tenons d'une plaque 2x2 en un slot). Les
slots répétés ont l'id `<id>#i_j`, la dernière répétition variant le plus vite.

Les paramètres d'une étape sont ses clés libres : un nombre est un paramètre
(`r`, `h`, `segs`, `n`, `dx`…), sinon c'est un renvoi à une autre étape (`a`,
`b`, `src`). Les transformations s'appliquent comme dans rBang : déplacer,
tourner (degrés), mettre à l'échelle. Une brique sans `racine` n'a pas de
géométrie : elle est importée (ses slots servent) mais pas dessinée.

Les opérations booléennes `union`, `subtract`, `intersect` et `xor` renvoient
à leurs opérandes `a` et `b`. `xor` (le OU exclusif, depuis Briques 1.00) garde
ce qui est dans a ou dans b mais pas dans les deux : (a − b) ∪ (b − a). Une
version antérieure ne lit pas une brique qui l'emploie.

Une `union` qui n'a qu'un opérande `a`, sans transformation, est une
enveloppe : elle vaut son opérande. Nommée `départ` et placée au départ d'une
chose (l'opérande `a` ou `src` d'une de ses étapes), elle marque ce départ comme
une autre chose (depuis Briques 1.10) : le mode Recette la montre alors sur une
ligne « chose » au lieu de dérouler ses étapes dans celle qui l'emploie. Le
calcul n'en dépend pas.

Une étape `genre = maillage` montre un maillage importé, gardé dans la brique
et désigné par `maillage = <id>` ; seuls les maillages qu'une étape montre sont
écrits. Indices de faces comptés depuis 1, comme dans un OBJ ; le maillage est
fermé et orienté vers l'extérieur (vérifié à l'import) :

    [etape step-vd3qs5n]
    genre = maillage
    nom = essai-prisme
    maillage = ma-mxwekbsp

    [maillage ma-mxwekbsp]
    fichier = essai-prisme.obj
    v = 0.8 0 0
    …
    f = 1 2 3
    …

Une étape `genre = procedure` (0.70) exécute une procédure (voir
[Procédure](#procédure)) copiée dans la brique, désignée par `procedure = <id>` :
la brique reste autonome sans la bibliothèque. Ses valeurs sont les clés `p.<nom>`
(texte, comme le script les reçoit) ; `unite` : 1 mm du script en unités. Le
script est écrit une ligne par `ligne`, derrière un `|` qui garde l'indentation ;
seules les procédures qu'une étape exécute sont écrites. Le script reçoit
`niveau`, le niveau de détail calculé (0 à 3). Ses faces prennent l'aspect de
l'étape.

    [etape step-k2v9m0a]
    genre = procedure
    nom = Vis ISO
    procedure = vis-iso
    unite = 0.01
    p.taille = M6
    p.longueur = 20

    [procedure vis-iso]
    ligne = |//! nom = Vis ISO
    ligne = |fn cotes(t) {
    …

Une procédure qui reçoit des profils (1.30) en garde la copie, comme la
procédure elle-même, dans des sections `[profil <id>]` (les clés d'un
[profil](#profil)) ; seuls les profils que des étapes désignent sont écrits.

    p.profil = pf-oblong

    [profil pf-oblong]
    nom = oblong 30 × 10
    ferme = oui
    depart = -10 -5
    …

Une étape `genre = transition` : `rx`, `rz`, `x`, `z`, `h_cylindre`,
`h_transition`, `h_prisme`, `segs`, `segs_transition`.

Une primitive (un maillage, une procédure) peut porter `aspect = <id>`, et la brique aussi,
dans son en-tête ; l'aspect de la brique couvre alors ses faces restées neutres.
Sans aspect, une brique est d'un gris neutre.

Depuis la 0.58, une brique ne porte plus de `couleur` : au premier lancement,
chaque `couleur = #rrggbb` devient `aspect = as-rrggbb`, et l'aspect
`as-rrggbb` (nom : la couleur en clair et son code, brillance 0.3) est créé s'il
manque ; le fichier `.couleurs-converties` marque la conversion faite. Une
`couleur` encore lue plus tard vaut cet aspect.

## Aspect

    format = briques-aspect 1
    id = as-usine
    nom = usiné
    couleur = #c9cdd1
    brillance = 0.85

La brillance va de 0 (mat) à 1 (poli). Les faces naissent avec l'aspect de leur
chose, ou neutres (la couleur de la brique). À l'union, à l'intersection et à
l'exclusion, les
faces neutres d'une opérande prennent l'aspect qui couvre la plus grande surface
de l'autre ; à la soustraction, un outil sans aspect prend celui de la pièce,
un outil qui en a un l'imprime ; les congés et chanfreins de jonction prennent
celui de la première opérande. Les niveaux de détail en cache groupent leurs
faces par aspect (`usemtl <id>`, `brique` pour les neutres), décrits dans
`brique.mtl`.

`palette.txt` : une couleur `#rrggbb` par ligne, les pastilles du panneau
Aspects ; créé depuis les couleurs des aspects s'il manque.

Non repris de rBang : les maillages OBJ (geoLow/Medium/High) et segConfig,
Briques calculant sa géométrie depuis l'arbre CSG ; createdAt.

## Type de slot

    format = briques-slot 1
    id = st-hvq44gj
    nom = system stud

Modifié dans le panneau Méca, un type de slot ou une liaison gagne
`modifiee = <date ISO>`.

## Liaison

    format = briques-liaison 1
    id = li-qdbuh7g
    nom = pivot friction medium
    genre =
    paire = st-kv5ni7k st-h0fwzps
    paire = st-9u1bw6t st-urpt6bo

    [ddl]
    genre = rotation
    axe = 0 0 1
    min =
    max =
    pas =
    amortissement = 0

    [ddl assemblage]
    genre = rotation
    axe = 0 0 1
    min =
    max =
    pas =

`genre = weld` pour une liaison soudée. `[ddl]` : degrés de liberté en
simulation (dof de rBang) ; `[ddl assemblage]` : à l'assemblage (asmDof).

## Construction

Autonome : elle référence ses briques par id et embarque la copie de leur
définition, ainsi que celle des types de slots et des liaisons qu'elles
utilisent. L'application peut l'ouvrir seule ; elle signale une copie dont la
brique du catalogue a changé depuis (`modifiee` différente).

    format = briques-construction 1
    id = co-1797555006164
    nom = Construction 2
    modifiee = 2026-12-18T…

    [instance bi-1]
    brique = br-51a69db
    position = -1.5 0.2 3
    rotation = 0 0 0 1

    [brique br-51a69db]
    nom = system plate 1x2
    …                                (les clés d'un fichier .brique)

    [brique br-51a69db slot sl-y35vuzi]
    type = st-hvq44gj
    …

    [brique br-51a69db etape step-umo5n0o]
    …

    [slot st-hvq44gj]
    nom = system stud

    [liaison li-qdbuh7g]
    nom = pivot friction medium
    paire = st-kv5ni7k st-h0fwzps

    [liaison li-qdbuh7g ddl]
    …

    [aspect as-usine]
    nom = usiné
    …                                (les clés d'un fichier .aspect)

Les liaisons embarquées sont celles dont une paire relie deux types de slots
présents dans les briques de la construction. Les aspects embarqués sont ceux
que ses briques utilisent ; à la lecture, un aspect `as-rrggbb` manquant est
recréé depuis son id.

## Procédure

Un script [Rhai](https://rhai.rs), précédé d'un en-tête en lignes `//!` (des
commentaires pour Rhai) :

    //! nom = Vis ISO
    //! description = Vis métrique ISO …      (répétable, les lignes se suivent)
    //! echelle = 0.01
    //! param taille : choix M2|M2,5|M3|M4|M5|M6|M8|M10|M12|M16|M20|M24 = M6
    //! param longueur : nombre 1..300 = 20 -- en mm, sous la tête
    //! param segments : entier 6..96 = 24 -- sommets par tour (multiple de 6)
    fn cotes(t) { … }
    …
    union(tete, tige)

L'id est le nom du fichier. Un paramètre est `nombre a..b`, `entier a..b`,
`choix a|b|c` ou `profil` (1.30 ; sa valeur est l'id d'un profil), avec sa valeur par défaut après `=` et son aide après `--`.
L'aide peut finir par une condition (0.70, correctif 1) : `-- en mm ; si
reglages = detailles` (ou `-- si reglages = detailles`, `= a|b` pour plusieurs
valeurs) ; le paramètre n'est montré que si elle tient, mais le script le reçoit
toujours. Le script reçoit chaque paramètre en variable (un choix en texte), et `niveau`
(0 : le détail le plus fin) ; ses cotes sont en millimètres, et sa dernière
expression est la pièce, multipliée par l'échelle (1 mm du script en unités ;
×0,01 : 100 mm font une unité). `throw "…"` dit pourquoi une pièce est
impossible ; un calcul trop long est arrêté.

Fonctions offertes, sur des pièces (volumes fermés) :

- `anneaux(liste, n)` et `anneaux(liste, n, cyclique)` : un volume fait
  d'anneaux de `n` sommets autour de Y (la méthode de MeshCraft), chacun
  `#{y: …, r: …}` (`r` : un rayon, ou un tableau de `n` rayons) ou
  `#{y: …, axe: true}` (un sommet sur l'axe) ; `cyclique` relie le dernier
  anneau au premier (un tore, un écrou) ;
- `hexagone(s, n)` : les `n` rayons d'un hexagone de `s` sur plats, pour `r` ;
- `pave(x, y, z)`, `cylindre(r, h, segments)` (axe Y), `maillage(sommets, faces)` ;
- `union(a, b)`, `soustraction(a, b)`, `intersection(a, b)` ;
- `deplacer(p, x, y, z)`, `tourner(p, ax, ay, az)` (degrés, autour de X, puis
  Y, puis Z), `echelle(p, k)` ou `echelle(p, kx, ky, kz)` ;
- `triangles(p)`, `volume(p)`.

Un paramètre `profil` arrive en tableau de points `[[x, y], …]` (en mm) : ses
courbes découpées selon `niveau` (3.20 : assez de pas pour que les cordes ne
s'écartent pas de la courbe de plus de 0,02 %, 0,06 %, 0,2 % ou 0,5 % de la
diagonale du profil ; au moins 2 pas pour une courbe qui n'est pas droite, au
plus 24, 12, 6 ou 3), un profil
fermé sans répéter son départ et tourné dans le sens direct, en commençant à son
départ. Pour s'en servir (1.30) :

- `reechantillonner(profil, n)` : `n` points à égale distance le long du
  contour, depuis son départ (`reechantillonner(profil, n, false)` pour un
  contour ouvert, qui garde ses deux bouts) ;
- `extruder(profil, h)` : le profil posé dans le plan XZ (x → X, y → Z),
  extrudé le long de Y sur `h`, centré ;
- `accorder(profils)` (1.40) : des profils fermés portés au même nombre de
  points (celui du plus détaillé ; les sommets de chacun sont gardés, les points
  ajoutés répartis sur ses côtés selon leur longueur), chacun recommencé au
  point où il se tord le moins par rapport au précédent ;
- `melanger(a, b, t)` (1.40) : deux profils accordés mêlés, 0 donnant `a` et 1
  donnant `b` ;
- `lofter(profils, hauteurs)` (1.40) : un volume qui passe d'un profil au
  suivant, chacun à sa hauteur le long de Y (croissantes), dans le plan XZ
  comme pour `extruder`, fermé par le premier et le dernier ; les profils sont
  accordés d'abord.

Un paramètre `profil` nommé `section` donne aussi `section_contours` (2.90) :
le tableau de tous ses contours, chacun un tableau de points ; fermé, la
matière tourne dans le sens direct et les trous dans le sens inverse (règle
pair-impair) ; ouvert, ce sont ses tracés tels quels. `section` seul reste le
premier contour, et les procédures écrites avant n'en voient pas plus.
`extruder`, `accorder`, `melanger` et `lofter` prennent aussi de tels
tableaux de contours : les faces d'`extruder` et de `lofter` sont alors
percées et chaque trou a sa paroi ; `accorder` et `lofter` relient les
contours dans l'ordre, et tous les profils doivent en avoir le même nombre.
Par exemple `extruder(section_contours, 5)` fait une rondelle d'un profil
percé.

Un paramètre `reseau` (1.60 : `param chemin : reseau = rs-coude`) désigne un
réseau de la bibliothèque, copié dans la brique en `[… reseau <id>]` comme un
profil ; le script le reçoit en `#{nom, sommets: [#{nom, x, y, z, cintrage},
…], aretes: [[a, b], …]}` (arêtes par rangs de sommets ; un script peut aussi
donner des noms). Pour s'en servir :

- `tubulure(reseau, exterieur)`, `tubulure(reseau, exterieur, interieur)`,
  `tubulure(reseau, exterieur, interieur, segments)` : le profil `exterieur`
  balayé le long des arêtes, sans vriller (son y suit la verticale au départ
  de chaque chemin) ; coudes cintrés au rayon de leur sommet (onglet vif à 0) ;
  à un nœud, les deux arêtes les plus alignées (135° au moins) forment le
  passage, les autres s'y piquent jusqu'à son axe ; sans passage, une rotule
  sphérique du rayon qui englobe le profil. Avec `interieur` (non vide : `[]`
  la laisse pleine), l'union des tubes intérieurs est retirée, ouverte aux
  bouts libres. `segments` : par quart de tour (8 par défaut). Un coude plus
  serré que le profil est refusé. `exterieur` peut aussi être un tableau de
  contours (2.90.2, `exterieur_contours`) : un contour et au plus un trou, le
  trou faisant l'intérieur (`interieur` doit alors être `[]`). La procédure
  Tubulure s'en sert dès que son profil extérieur est percé ;
- `balayer(profil, chemin)`, `balayer(profil, chemin, rayon)`,
  `balayer(profil, chemin, rayon, segments)` : le profil balayé le long d'un
  chemin de points `[[x, y, z], …]`, coudes cintrés à `rayon` (0 : onglets) ;
  un chemin qui revient à son premier point fait une boucle.

Au premier lancement, sans dossier `procedures`, la visserie de MeshCraft est
écrite : `vis-iso`, `ecrou-iso`, `rondelle-iso`, `tige-filetee`,
`goujon-iso`, `taraudage-iso`, avec `extrusion-profil` (1.30), `transition`
(1.40 : d'un profil à un autre, tronçons droits aux deux bouts, mélange doux
3t² − 2t³ ou droit) et `tubulure` (1.60 : un réseau, un profil extérieur,
creuse ou pleine, un profil intérieur).

## Profil

Un contour 2D (1.30), un fichier `profils/<id>.profil`, cotes en millimètres :

    format = briques-profil 1
    id = pf-oblong
    nom = oblong 30 × 10
    ferme = oui
    depart = -10 -5
    ligne = 10 -5
    courbe = 12.76 -5 15 -2.76 15 0
    …

Après `depart`, chaque `ligne = x y` va droit jusqu'au point, chaque
`courbe = c1x c1y c2x c2y x y` y va par une courbe de Bézier cubique (points de
contrôle c1 et c2, comme la commande `C` du SVG). Un profil `ferme = oui`
revient à son départ, par un segment droit si son dernier point n'y est pas.
`saut = x y` (2.70) lève le crayon : un nouveau tracé part de ce point, comme
la commande `M` du SVG. Chaque tracé revient ou non à son propre départ ; un
profil fermé referme chacun d'eux, et ses contours suivent la règle
pair-impair (2.80) : entouré d'un nombre impair d'autres, un contour est un
trou. Les contours ne doivent ni se croiser ni se couper. Une procédure
reçoit le premier tracé par son paramètre, et tous les tracés par le même nom
suivi de `_contours` (2.90). Les anciennes versions ignorent la clé `saut`.
Au premier lancement, sans dossier `profils`, sont écrits : `pf-cercle`,
`pf-ellipse`, `pf-rectangle`, `pf-rectangle-arrondi`, `pf-oblong` (et
`pf-cercle-16` depuis la 1.60).

Un profil peut porter un calque (1.70), une photo du dossier `calques`
(jpg, png ou webp) posée sous lui dans l'éditeur :

    calque = 586 245 1350 -1.5 0.5 booster-profil.jpg

soit le centre de la photo (x y, mm), sa largeur (mm ; la hauteur suit les
proportions de l'image), son angle (degrés, sens direct), son opacité (0 à 1),
le mot `miroir` si la photo est retournée (1.80, facultatif), et le nom du
fichier, qui peut contenir des espaces. Le calque n'appartient
qu'au fichier du profil : il ne fait pas partie de sa géométrie, n'est pas
copié dans les briques et ne compte pas dans les empreintes de calcul.

Ses points peuvent porter un type (2.00), qui règle leurs poignées pendant
l'édition :

    noeuds = sym sym lisse libre auto

un mot par point, du départ au dernier (celui qui revient au départ a le type
du départ) : `libre` (poignées indépendantes), `lisse` (alignées, de longueurs
indépendantes ; contre un segment droit, la poignée le prolonge), `sym`
(alignées et de même longueur), `auto` (calculées d'après les points voisins :
la direction du voisin d'avant au voisin d'après, chaque poignée au tiers de
son côté). Sans cette ligne, tous les points sont libres. Comme le calque, les
types n'appartiennent qu'au fichier du profil : la géométrie reste écrite en
entier par les `ligne` et `courbe`.

## Réseau

Des sommets 3D reliés par des arêtes (1.50), un fichier
`reseaux/<id>.reseau`, cotes en millimètres, Y vertical :

    format = briques-reseau 1
    id = rs-coude
    nom = coude
    sommet = s1 0 0 0
    sommet = s2 40 0 0 cintrage 15
    sommet = s3 40 40 0
    arete = s1 s2
    arete = s2 s3

`sommet = nom x y z` ; le nom, sans espace, est unique dans le réseau.
`cintrage r` (facultatif) donne le rayon du coude cintré à ce sommet, pour la
tubulure à venir (0 ou absent : onglet vif). `arete = a b` relie deux sommets
par leur nom ; ce qui suit les deux noms est réservé (une section le long de
l'arête, plus tard) et gardé tel quel. Au premier lancement, sans dossier
`reseaux`, sont écrits : `rs-coude` et `rs-collecteur`.

Un réseau peut porter une photo par plan de vue (1.80), posée en calque dans
les vues d'axe de l'éditeur :

    calque = xy 586 245 1350 -1.5 0.5 booster-cote.jpg
    calque = xz 0 0 900 0 0.75 miroir booster-dessus.jpg

Le premier mot est le plan : `xy` (côté, vu depuis +Z : u = x, v = y), `xz`
(dessus, vu d'en haut : u = x, v = −z) ou `zy` (face, vu depuis +X : u = −z,
v = y). La suite est celle du calque d'un profil, en coordonnées (u, v) du
plan. Comme pour les profils, les calques n'appartiennent qu'au fichier du
réseau : ni les procédures ni les empreintes de calcul ne les voient.

Dans espace.txt, une cellule Réseau en vue d'axe garde `vue = plan u v k`
(le point du plan au centre de la vue, en mm, et l'échelle en pixels par mm) ;
sans cette ligne, elle est en 3D.

## Dans l'espace

Un verse qui montre une construction l'enregistre dans
constructions/<id>.construction ; espace.txt n'en garde que l'id
(`construction = co-…`) au lieu des lignes `instance` actuelles.

## Corbeille

Supprimer une brique, une construction, un type de slot ou une liaison déplace son
fichier dans `corbeille/` (à côté de `briques/` et `constructions/`), hors du
catalogue.
Pour la récupérer, remettre le fichier dans son dossier. Un nom déjà pris dans la
corbeille reçoit un numéro (`br-xxx-1.brique`).
