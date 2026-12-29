# Briques

Modeleur et assembleur de briques mécaniques en 3D pour Android, écrit en Rust.
On y dessine des briques par géométrie de construction (CSG), on les munit de
points d'accroche (slots), puis on les assemble selon des liaisons mécaniques ;
une fois un assemblage verrouillé, Briques en calcule le graphe cinématique et
permet de faire jouer ses articulations.

<p align="center"><img src="docs/captures/booster-partie-cycle.png" width="480" alt="La partie cycle d'un booster : cadre, fourche, roues à jantes tôle ajourées et pneus à crampons, avec sa nomenclature"> <img src="docs/captures/assembleur.png" width="340" alt="Un assemblage de 50 briques dans une cellule Assembleur verrouillée"></p>

**Télécharger :** [briques-7.40.apk](https://github.com/s1pierro/briques-apk/releases/download/v7.40/briques-7.40.apk)
(Android 8 ou plus récent ; toutes les versions sur la page
[Releases](https://github.com/s1pierro/briques-apk/releases)).

Au premier lancement, accorder l'accès à tous les fichiers : Briques range son
catalogue dans `/sdcard/Briques`. Il part avec un socle méca — les types de
slots axe, trou d'axe, tenon, logement… et les liaisons pivot et encastrement —
mais sans brique. *Installer les exemples*, dans le panneau Constructions, y
ajoute le **scooter tout-terrain** de la capture ci-dessus (d'après un MBK
Booster) : sa construction, ses cinq briques, les profils et réseaux de son cadre
et de ses roues, à ouvrir, démonter et modifier. Le lien n'écrit que les
fichiers absents. « Nouvelle brique », dans le panneau Briques, crée un premier
cube à retravailler.

## L'espace de travail

L'écran est pavé de **cellules**, qu'on partage et redimensionne librement.
Chaque cellule montre un **verse**, toujours une liste de briques posées (une
seule, plusieurs, ou aucune), et travaille dans un **mode** ; plusieurs
cellules peuvent montrer le même verse, dans des modes différents, côte à côte.
Un assemblage libre suit le catalogue ; une construction enregistrée garde ses
propres copies. Le catalogue change la brique d'un verse qui n'en a qu'une ; le
Modeleur, les Étapes, la Recette et les Slots travaillent sur un verse d'une
seule brique. La barre d'état de chaque cellule donne le mode, le verse, et les
commandes Partager / Fermer.

| Mode | Rôle |
|---|---|
| Visualisation | voir une brique ou un assemblage, éclairage au choix (doux, standard, studio) |
| Modeleur | la brique en 3D, l'étape CSG choisie à sa place, le reste en fantôme, axes gradués |
| Étapes | l'arbre CSG : paramètres, transformations, structure, diagnostic |
| Recette | expérimental : le même arbre CSG lu et modifié comme des recettes |
| Slots | les slots de la brique en 3D et les degrés de liberté de leurs liaisons |
| Liste des slots | les slots en liste : position, orientation, répétitions |
| Assembleur | poser, régler, retourner, retirer des briques ; verrouiller l'assemblage |
| Graphe | le graphe des classes d'équivalence d'un assemblage verrouillé |
| Nomenclature | les briques du verse par référence : quantités, tags, slots, volume total ; sommets et faces de chaque niveau de détail (3.30.1) |

Trois panneaux s'ouvrent par des pastilles dans la barre du bas : **Briques**
(le catalogue), **Méca** (types de slots et liaisons) et **Constructions**.
L'agencement des cellules, leurs caméras et leurs réglages sont gardés d'une
session à l'autre.

**Trackball** (7.10) : dans le coin haut droit d'une vue 3D, la sphère à gauche
de Recadrer libère la caméra de son orbite autour de Y. Un glisser fait alors
tourner la vue autour des axes de l'écran, sans butée : on passe par-dessus et
dessous, l'horizon peut basculer, sans blocage de cardan. La vue part d'où elle
est ; revenir à l'orbite garde la direction du regard et remet l'horizon
d'aplomb. L'icône est en couleur d'accent tant que le trackball est mis ; le
réglage est gardé par cellule. L'éclairage et les icônes suivantes se décalent
d'un cran vers la gauche. Depuis la 7.20, le trackball est le mode par défaut :
toute cellule qui n'a pas été remise en orbite le prend.

**Métrologie** (3.00) : dans une cellule Visualisation ou Modeleur, l'icône de
la face (coin haut droit, à gauche de l'éclairage) arme l'outil. Un toucher sur
la pièce explore la face qui le porte : disque (son diamètre), anneau (ses deux
diamètres), autre face plane (son aire), ou point d'une surface courbe ; avec
son centre et sa normale, dans l'unité de la brique. Deux mesures A et B donnent
leur distance, leurs écarts et l'angle de leurs normales. *Repère A*, *Repère B*
ou *Repère milieu* (axe de A vers B) gardent un repère r1, r2… ; dans la
recette, toute ligne propose alors *Orienter Z selon* (l'origine reste en place)
et *Centrer l'origine sur* ce repère, calculés dans l'ordre des transformations
de Briques (déplacer, puis tourner, puis mettre à l'échelle) et à travers les
choses qui la contiennent. Une fois orientée, le z de son déplacement avance le
long de l'axe. Dans la Liste des slots (3.10), *Poser sur* rN met le slot choisi
sur le point du repère, son axe Z selon l'axe du repère, ou à l'opposé (*Z
inversé*) : deux slots joints font coïncider leurs repères, Z compris. Le repère
doit avoir été pris sur la même brique.

## Modeler une brique

Une brique est un arbre d'étapes CSG : primitives (cube, cylindre aux bouts
chanfreinés ou arrondis, cône, cube arrondi, transition d'une ellipse à un
rectangle, maillage importé), opérations (union, soustraction, intersection, exclusion), répétitions, chacune
avec ses déplacements, rotations et mises à l'échelle. Une répétition fait n
copies : chacune décalée du *pas* (dx dy dz) et tournée du *tour* (rx ry rz, en
degrés, lus comme une rotation, autour de l'origine de l'étape) par rapport à
la précédente — les trous d'un voile de jante, 12 copies à 30° autour de Z ;
les deux ensemble dessinent une hélice. Une union peut chanfreiner
les arêtes creuses qu'elle crée (le pied d'un tenon sur une plaque) : biseau
droit, ou congé arrondi avec plusieurs segments, posé sur les faces (même
courbes) tout au long de la jonction, coins et passages de bord compris ; il
ne s'amincit que là où une face s'arrête de front. Le mode Étapes permet de
tout modifier : paramètres, ajout, duplication et suppression d'étapes, renvois
entre étapes, changement d'opération ou de racine. Le diagnostic signale les
arêtes ouvertes, sommets confondus, faces superposées et parois sans épaisseur.
La brique s'affiche dès son maillage prêt ; les diagnostics suivent en fond, et
la barre d'état montre la réévaluation en cours (phase, étape, durée).

**Niveaux de détail.** Chaque brique du catalogue est mise en cache en
Wavefront dans `Briques/rendus/<id>/lod0.obj` … `lod3.obj` (avec `brique.mtl`),
calculés en fond : le niveau 0 tel que la recette, puis des primitives de moins
en moins segmentées, sans jonctions chanfreinées aux niveaux 2 et 3. Chaque
fichier porte l'empreinte de la recette (il est refait si elle change) et son
diagnostic ; une brique dont le niveau 0 est à jour s'affiche sans calcul (une
icône le signale dans le coin de la vue), et une copie de travail non modifiée
s'affiche aussitôt pendant que son calcul complet se fait. Changer de brique
interrompt le calcul en cours. Dans le panneau Briques, le diagnostic de chaque
niveau se déplie d'un toucher ; « Diagnostic » est en rouge s'il relève une
anomalie.

Le mode Recette, expérimental, présente le même arbre autrement : chaque
« chose » est une suite d'étapes (**+** ajoute, **−** retire, **&** garde
l'intersection, **‖** garde l'exclusion, ce qui n'est que dans l'un ou l'autre),
suivies des déplacements, rotations, mises à l'échelle et répétitions qui
s'appliquent à tout ce qui précède. La racine, marquée d'une couronne, vient en
dernier ; l'en-tête permet de renommer la brique, et montre, repliable
derrière la ligne *diagramme*, le diagramme de son arbre : les opérations aux
couleurs de leurs signes, les feuilles à celles des primitives et procédures,
les transformations et répétitions en bleu. Toucher une étape la choisit,
elle seule, et ouvre sous elle ses champs (paramètres, x y z, × n, pas et tour) et ses
gestes : un sélecteur de quatre signes change l'opération, et une ligne
*Insérer* avant et après l'étape choisie (*Ajouter* après la dernière) y place
une primitive ou une autre chose (+ − & ‖), une transformation ou une
répétition. Toucher le titre d'une chose permet de la renommer, et ses icônes la
copient, la prennent pour racine ou, libre, la suppriment ; une ligne *Ajouter*
suit alors sa dernière étape. Devant le nom de toute chose autre que la racine,
une brique marquée sur sa gauche d'une flèche d'accent l'exporte (7.00) : la chose devient la
racine d'une brique neuve du catalogue, à son nom, avec ses sous-étapes, les
copies des procédures, profils, réseaux et maillages dont elle se sert, la
couleur et l'aspect de la brique d'origine, et aucun slot ; la brique en cours
reste ouverte, inchangée. À l'inverse (7.30), le bloc d'ajout (Union,
Soustraction, Intersection, Exclusion) propose aussi, sous « brique : », les
briques que montrent seules les autres verses (pas un verse vide, ni une
construction de plusieurs briques, ni la brique en cours) : sa recette est
copiée dans la brique, à l'origine, comme une chose à son nom, avec les copies
de ses procédures, profils, réseaux et maillages, sans ses slots ; elle se
place ensuite par Déplacer et Tourner, et ne suit plus la brique d'origine.
Ses primitives sans aspect prennent celui de la brique qui la reçoit. Le nom d'une chose est indépendant de celui de sa
première primitive. Un œil devant une étape qui emploie une chose y mène ; sous
le titre, la liste de ses emplois mène à chaque chose qui l'emploie. Sous une
étape ajoutée (+), *jonction* règle le chanfrein de sa jonction avec ce qui
précède. *Monter* et *Descendre* changent l'ordre des étapes d'une chose quand
l'échange garde un sens (une soustraction ne commence pas une chose). Une chose
peut en prendre une autre pour départ : elle reste alors une chose, sur sa
ligne, au lieu de se fondre dans celle qui l'emploie ; une chose peut ainsi
n'être que l'union d'autres choses. *Dissoudre la chose*, sur ce départ, fait
de ses étapes les premières de la chose qui l'emploie. *Envelopper dans une
chose*, sur une ligne primitive ou procédure, la place dans une chose neuve, à
la même place et sans changer la géométrie, pour lui ajouter des étapes (un
cylindre moins son passage d'axe, par exemple) : la chose prend le nom de la
forme si elle en a un, la forme celui de son genre, sinon la chose est
« Chose n » ; la forme garde ses transformations.

Une chose que rien n'utilise est *libre* : elle est montrée en tête, un cube
en pointillés devant son nom. *Nouvelle chose* en crée une (« Chose n »), qui
part d'une primitive, d'une procédure ou d'une autre chose ;
l'ajouter à une autre chose l'intègre à la brique, et retirer l'étape qui
l'utilise la détache, libre à nouveau, sans rien perdre. Seule la corbeille,
sur une chose libre, l'enlève vraiment, après confirmation. Prendre une chose
pour racine en fait la brique entière ; la copier en fait une copie libre et
indépendante, choses qu'elle utilise comprises.

Les modifications se font sur une copie de travail : *Enregistrer*,
*Enregistrer une copie* ou *Abandonner*.

![Modeleur et Étapes côte à côte : l'étape choisie à sa place, la brique en fantôme](docs/captures/modeleur.png)

### Les tags d'une brique

Une brique porte des **tags**, ses familles : autant qu'on veut, par exemple
*mcpherson, suspension, essai* (4.60). Les modes Étapes et Recette (4.60.1) les
montrent sous le nom de la brique, dans un champ où ils se séparent par des virgules (hors saisie, un
champ montre le début de son texte, 4.70.1) : on y ajoute,
retire ou renomme un tag. Sous le champ, les tags des autres briques que
celle-ci n'a pas, les plus portés d'abord : un lien « + tag » l'ajoute ; la
liste se replie et se déplie (4.70). Ils
s'enregistrent avec la brique. La famille et la sous-famille des anciennes
briques (*technic · pin*) deviennent leurs deux premiers tags. Le panneau
Briques et la nomenclature les affichent.

Le panneau Briques filtre par tags (4.70) : juste sous « Nouvelle brique »,
avant l'import d'un maillage (4.70.1), une ligne repliable « filtre par tags » ; dépliée, chaque tag avec le nombre de
briques qui le portent. Un toucher le choisit ou le retire ; ne restent que
les briques qui portent **tous** les tags choisis (la brique choisie reste
toujours visible). « toutes » retire le filtre. Repliée, la ligne rappelle le
filtre en place et combien de briques il garde.

**Familles et séries (7.40).** Le panneau Briques range le catalogue en arbre.
Chaque brique a une **famille** : un chemin de branches séparées par « / »
(*Technic/Poutres*), saisi sous les tags dans les modes Étapes et Recette, ou
choisi parmi les familles proposées ; sans famille, elle va dans « Non
classées », à la fin. Les branches se replient, avec leur compte de briques ;
celle de la brique choisie se déplie d'elle-même, un filtre de tags les déplie
toutes, et les branches dépliées se gardent dans `espace.txt`. Dans une branche,
tout est dans l'ordre naturel (*1x2* avant *1x10*), et les briques d'une même
**série** tiennent sur une rangée : leur nom sans son premier mot de dimension
(*poutre technic … holder*), puis une dimension par brique (*1x3 1x5 1x7 1x9*),
qui se touche comme une brique. Une série demande deux briques au moins ; le
nom suffit, rien ne s'enregistre pour elle. Les fichiers d'avant la 4.60, qui
ont une `sous_famille`, gardent leur ancienne lecture : leur famille reste un
tag.

## Slots et mécanique

Un **slot** est un point d'accroche orienté, d'un certain **type** (tenon,
creux, axe…). Il peut se répéter en ligne ou en grille. Une **liaison** dit
quels couples de types peuvent s'accrocher et avec quels degrés de liberté :
ceux de l'assemblage (crans pour régler une pièce posée : 16 par tour ou 20
sur une course, sauf pas donné) et ceux de la simulation (l'articulation
elle-même : rotation, translation, ou aucun pour une liaison rigide ; sans pas
donné, elle se règle en continu). Tout cela s'édite dans le panneau Méca, où
une nouvelle liaison peut partir d'un modèle (pivot, glissière, pivot glissant,
rotule, cardan, encastrement) : elle est créée avec ses degrés de liberté et ses deux
types de slots (« tige de glissière », « fourreau de glissière »), qui suivent
son nom quand on la renomme. Sous chaque degré de liberté borné, une ligne dit
ce qu'il mesure, et « Inverser » échange les deux types d'une paire. « Dupliquer
la liaison » la copie avec de nouveaux types de slots (« tige de piston 2 ») ;
les liens X, Y, Z et Inverser placent l'axe d'un degré de liberté, et « Comme
en simulation » reprend à l'assemblage les degrés de liberté de simulation.
Deux slots sont joints quand ils coïncident à 0,01 unité près (1 mm à l'échelle
d'un véhicule de 100 mm l'unité) ou, par une glissière, quand l'un est sur l'axe
de l'autre et dans sa course. Une course se lit dans le sens de la paire de la
liaison : le premier type mesuré depuis le second (la tige enfoncée dans le
fourreau est négative, sa pleine détente à 0).

Les sections « Types de slots » et « Liaisons » du panneau Méca se replient en
touchant leur titre (4.80). Dès que le panneau est assez large, les types de
slots se rangent sur plusieurs colonnes : le type choisi s'ouvre sous sa
rangée, sur toute la largeur. Les liaisons restent sur une colonne ; la liaison
choisie est encadrée à la couleur d'accent, aux arrondis du thème, et ses
sections (Emboîte, DDL simulation, DDL assemblage) se replient aussi. En tête
du cadre, le champ de son nom remplace sa ligne, un ✕ à droite la quitte ; en
bas, « Dupliquer » et « Supprimer » ont chacun leur icône ; min et max d'un
degré de liberté sur une ligne, son pas sur la suivante (4.80.1).

Chaque liaison de la liste porte l'icône de son genre (4.90,
dev-rust/icons/s1p--ddl-*.svg) : pivot, pivot glissant, glissière, rotule,
soudure — trait fin pour ce qui bouge, épais pour ce qui porte. Dans la
liaison choisie, le genre d'un degré de liberté se choisit dans un
interrupteur à icônes : le genre en place, plein à la couleur d'accent, montre
son nom ; une corbeille au bout le retire. Les modèles d'une nouvelle liaison
portent aussi leur icône (5.00).

## Assembler

- **Poser** : glisser une brique d'une cellule Assembleur à une autre ; elle
  s'accroche par le slot touché sur le slot visé, selon une liaison de la méca.
- **Régler** : toucher une brique posée la sélectionne ; ses jonctions
  apparaissent, et les degrés de liberté d'assemblage de la jonction choisie se
  règlent par des cadrans en 3D et des réglettes.
- **Retourner** une brique sur une jonction à deux sens, ou la **retirer**.
- **Enregistrer** l'assemblage comme construction (sur elle-même ou comme
  nouvelle construction), la renommer, la rouvrir depuis le panneau
  Constructions.
- **Verrouiller** une cellule (cadenas de sa barre d'état) : l'assemblage est
  figé, et le glisser-déposer copie alors tout le bloc dans une autre cellule.

## Le graphe des classes d'équivalence

Au verrouillage, Briques regroupe les briques reliées par des liaisons rigides
en **classes d'équivalence** ; les liaisons mobiles deviennent les arêtes d'un
graphe, dessiné par le mode Graphe avec la **mobilité** de l'assemblage
(le nombre de mouvements indépendants : le rang des contraintes de fermeture,
calculé à la pose actuelle, à côté de la formule de Grübler généralisée et du
nombre de contraintes redondantes ; une boucle plane, aux axes parallèles,
n'en impose que 3 sur 6). Les jonctions coaxiales d'une même liaison
sont regroupées.

Dans la cellule verrouillée, toucher une brique choisit sa classe ; ses
liaisons apparaissent, et leurs réglettes font tourner ou glisser, autour de
l'articulation, le côté opposé au **bâti** et tout ce qui en dépend, en continu
ou au pas des degrés de liberté de simulation de la liaison. Le bâti ne bouge
jamais : c'est la classe la plus encombrante (la somme des volumes des boîtes
de ses briques), ou celle choisie par « Prendre pour bâti » au bas d'une classe
touchée dans le mode Graphe (le choix est gardé dans la construction ; le bâti
porte le symbole de la masse). « Recentrer », au bas de la classe du bâti,
ramène la construction entière pour que le repère propre de la brique du bâti
soit celui du monde : son origine sur l'origine, ses axes alignés.

Pour **fermer une boucle**, glisser dans la cellule verrouillée un slot libre
sur un slot compatible et libre d'une autre classe : Briques cherche, par
moindres carrés amortis, les valeurs des liaisons du chemin qui relie les deux
classes dans le graphe. Les deux slots bougent chacun de son côté de la
boucle, et la solution retenue est celle qui bouge le moins (le déplacement de
toutes les briques entraînées), dans les bornes des liaisons, course de la
liaison qui ferme comprise. Les deux slots coïncident alors, et le graphe
compte la nouvelle liaison ; sinon rien ne bouge, et l'avis dit l'écart qui
reste.

La réglette d'une liaison **prise dans une boucle** la mène : les autres
liaisons de la boucle suivent pour la garder fermée, de la façon qui bouge le
moins (un arbre couvrant du graphe, enraciné au bâti ; chaque liaison hors de
l'arbre est une condition de fermeture). Au-delà de ce que le mécanisme
permet (une course épuisée, un point mort), il s'arrête à la position la plus
avancée et l'avis signale la butée ; une boucle sans mobilité ne bouge pas. Une
rotule y joue de ses trois rotations, autour de son centre : elle n'a pas de
réglette et suit les autres liaisons (une jambe de force, une biellette de
direction tenue par deux rotules).

**Cardan** (7.20) : un degré de liberté de genre *cardan* (icône : le
croisillon entre ses deux chapes) laisse incliner deux pièces autour des deux
axes d'un croisillon, perpendiculaires à son axe, l'arbre, et bloque la
rotation autour de l'arbre, qui est transmise : une boule à ergots dans sa
cloche fendue, un joint de cardan. Le croisillon a un axe a, porté par le
second type de la paire, et un axe b, porté par le premier ; a est la
perpendiculaire à l'arbre la plus proche de X (Y si l'arbre est presque X),
b = arbre × a. Ses bornes valent pour les deux inclinaisons (± 45° dans le
modèle « cardan », dont les types de slots sont « ergots » et « cloche »). À
l'assemblage et dans le graphe, il a deux réglettes : la première tourne
autour de l'axe a du pivot, la seconde autour de l'axe b de la pièce mobile,
qui la suit — la vraie cinématique du croisillon, sans dérive ; dans une
boucle, ce sont deux inconnues du solveur, et une liaison de fermeture cardan
garde ses deux axes perpendiculaires. Un cardan seul n'est pas homocinétique :
cassé, il fait onduler la vitesse de sortie ; deux cardans bien orientés
s'annulent.

Sous la réglette d'un pivot sans bornes, **« Entraîner »** en fait un moteur :
une vitesse de -120 à 120 tours par minute, gardée au lâcher, qui fait tourner
la liaison en continu (et suivre la boucle : l'embiellage tourne, le piston
monte et descend). Le ramener au centre l'arrête, comme une butée ou le choix
d'une autre liaison. Un slot posé retourné sur son pivot se mesure dans le
même sens que les autres.

![Trois cellules : un assemblage verrouillé, une classe tournée de 45° sur son pivot, et le graphe de ses classes](docs/captures/graphe.png)

**Transition.** Une ellipse (`rx`, `rz`) devient un rectangle (`x` × `z`) le
long de Y : une longueur d'ellipse pure, la transition (sections mêlées selon
une courbe en S, sans pli aux jonctions), une longueur de rectangle pur. Pour un
conduit, comme le transfert d'échappement d'un cylindre.

**Maillages importés.** Un fichier OBJ déposé dans `Briques/import` apparaît
dans le panneau Briques : il est lu, ses sommets soudés, puis diagnostiqué ; un
maillage ouvert, non-variété, à faces doublées ou mal orienté est refusé. Mis à
l'échelle (un OBJ est souvent en millimètres) et placé (origine telle quelle,
centre, base), il s'ajoute à la copie de travail, uni à sa racine, ou devient
une brique neuve. Il est gardé dans le fichier de la brique, qui reste autonome.
Un niveau de détail en cache, sans anomalie, s'exporte en OBJ vers ce dossier :
une brique devient ainsi une primitive figée, plus légère, d'une autre.

**Mode Maillage** (5.10). Un OBJ abîmé, ouvert ou élagué se nettoie avant de
devenir une brique. Le panneau Profils, réseaux et maillages l'importe dans la
bibliothèque (`Briques/maillages`), dans l'unité du fichier (mm, cm, m ou
unités Briques), sans rien souder. Une cellule Maillage le montre en haut, les
faces des deux côtés (le dessous en ocre, vu par un trou), les arêtes de bord
en rouge et celles de trois faces ou plus en bleu ; en bas, son bilan et les
nettoyages, un lien chacun : souder les sommets confondus, retirer les triangles
dégénérés ou en double, les replis (sur une arête à trois faces ou plus, ne
garder que les deux qui se prolongent), les îlots (morceaux de moins de 2 % du
plus gros), boucher les trous d'au plus 8 arêtes, orienter les faces vers
l'extérieur, ou tout à la fois. On modifie une copie de travail, à enregistrer
ou abandonner ; fermé, le maillage devient une brique neuve.
Les trois sections du panneau (profils, réseaux, maillages) se replient, et
leurs listes passent sur plusieurs colonnes quand le panneau est assez large
(5.10.1), comme dans le panneau Méca.

**Bord propre et symétrie** (5.20). Avant de fermer une grande ouverture, son
bord se reprend. Le bilan compte les dents (triangles à deux arêtes de bord, en
jaune), les sommets en zigzag et les encoches (creux de moins de 60°), en
orange. « Araser les dents » les retire, « Combler les encoches » y pose un
triangle, « Lisser » rapproche chaque sommet du bord du milieu de ses voisins,
sur la surface (à répéter). « Chercher le plan » trouve le plan de symétrie
parallèle à un plan d'axes qui rapproche le plus le maillage de son reflet (son
écart médian et à 95 % est affiché, sa position se règle) ; il est dessiné en
translucide et gardé dans le fichier (`symetrie = z 69.6`). Le bilan compte les
défauts du bord de chaque côté ; « Garder z < … » coupe au plan, garde ce côté
et le complète par son reflet, soudé sur le plan.

**Fermer l'ouverture** (5.30). Le bord propre, « Fermer l'ouverture » ferme la
plus grande : son bord, vu dans son plan moyen, est découpé en triangles (par
oreilles, puis au critère de Delaunay), affiné jusqu'à la taille des arêtes du
bord, et le fond est tendu en membrane sur le bord. Avec un plan de symétrie,
« Garder z < … » refait ensuite un fond symétrique. Fermé, le maillage devient
une brique.

**Briques ouvertes** (5.40). Un maillage ouvert devient aussi une brique
(« Nouvelle brique ouverte ») : une surface, rendue des deux côtés, sans volume
ni diagnostic. Elle se déplace, tourne, se met à l'échelle et se répète comme un
volume. Unie ou en exclusion, elle reste telle quelle, juxtaposée à l'autre
opérande ; soustraite ou intersectée, elle n'est pas un outil : les surfaces de
a restent entières, celles de b disparaissent. Elle ne compte dans aucun volume,
et le cache des rendus la garde telle quelle. Slots, assemblage et méca ne
changent pas.

**Placement des maillages** (5.50). Avant « Nouvelle brique », la rubrique
Brique choisit l'origine : telle quelle (celle du fichier), centre (le centre de
la boîte) ou base (centrée en X et Z, le plus bas en Y à 0, par défaut). Un plan
de symétrie passe alors par l'origine. Le décalage va dans le « déplacer » de
l'étape maillage : le maillage reste celui de la bibliothèque, tourne autour de
sa nouvelle origine, et « déplacer » à 0 le remet à la place du fichier.

**Repère du mode Maillage** (5.60). La vue montre les axes du Modeleur (X, Y,
Z gradués en unités de brique, 1 = 100 mm) à l'origine de la future brique :
ils suivent l'origine choisie et le plan de symétrie. Une croix grise marque
l'origine du fichier quand elle diffère. Le repère d'orientation, en bas à
gauche, montre ou cache les axes.

**Maillages dans la recette** (5.70). Dans le mode Recette, une nouvelle chose
peut commencer par un maillage de la bibliothèque, ouvert ou fermé, et Union,
Soustraction, Intersection et Exclusion proposent aussi la liste des maillages.
Le maillage est copié dans la brique (une copie déjà là est gardée) et placé à
l'origine choisie dans le mode Maillage (base par défaut), par le « déplacer »
de son étape.

**Simplifier et exporter** (5.80). Dans le mode Maillage, « Simplifier » fusionne
les arêtes (par quadriques d'erreur) tant que la surface ne s'écarte pas de plus
de la tolérance choisie (0,2, 0,5, 1 ou 2 mm). Le bord ne glisse que le long de
lui-même, un sommet du plan de symétrie y reste, et aucune face ne se retourne.
« Exporter en OBJ » écrit le maillage tel qu'il est, en mm, dans Briques/import,
pour le retoucher dans un autre logiciel puis le réimporter.

**Mécanique protégée** (5.90). La copie de travail du panneau Méca (types et
liaisons créés ou modifiés, pas encore enregistrés) est gardée dans
Briques/brouillons/meca à chaque changement, et reprise à la relance de
l'application : rien ne se perd avant « Enregistrer » ou « Abandonner ».
Enregistrer une brique dont un slot utilise un type absent de la méca
enregistrée le signale : type encore dans la copie de travail (à enregistrer
dans Méca), ou type inconnu (aucune liaison possible).

**Clavier à côté du champ** (6.00). Le clavier flottant se pose à côté du champ
de saisie qui l'appelle : dessous, dessus, à droite ou à gauche, le premier côté
où il tient en entier, et garde ce côté tant qu'il y tient. Tiré par son
bandeau, il reste où on le pose jusqu'au champ suivant. Flottant ou posé en bas,
le clavier a la couleur d'accent pour fond.

**Mise à jour des maillages** (6.10). Une brique garde une copie de chaque
maillage qu'elle montre. Dans la Recette, la ligne d'un maillage dit si la
bibliothèque en a une autre version (retouché, simplifié…) et propose « Mettre
à jour le maillage » : la copie reprend la version de la bibliothèque, le
placement de l'étape reste le même. Pilote : `recette maj` liste aussi les
maillages, `recette maj maillage <id>` ou `recette maj tout` les reprend.

**Export GLB d'une construction** (6.20). Dans le mode Graphe (une cellule
Assembleur du verse verrouillée), « Exporter en GLB » écrit la construction
dans Briques/export/<nom>.glb, avec une armature déduite des liaisons : un os
par classe d'équivalence, le bâti à la racine, les autres enchaînés du bâti
vers l'extérieur, chacun posé sur le pivot de sa liaison (axes des degrés de
liberté dans son repère). Chaque sommet suit en entier l'os de sa classe (peau
rigide) ; les aspects deviennent des matériaux. Les données de Briques sont dans
les `extras` : classe, briques, liaison (genre, degrés de liberté, bornes en
degrés ou en mètres, pas, amortissement) ; à la scène : construction, bâti,
mobilité, et les liaisons qui ferment une boucle. En mètres, Y en haut. Le
niveau de détail se choisit à côté (0 : celui de l'Assembleur ; un niveau
absent du cache se replie sur 0). Pilote : `graphe-exporter [niveau]`.

**Aspects.** Une chose peut porter un aspect de faces : brut de fonte, usiné,
peint… (une couleur et une brillance). Une soustraction imprime l'aspect de son
outil, s'il en a un : l'alésage d'un cylindre peint sort usiné. Une union, une intersection ou une exclusion donne
aux faces sans aspect celui de la chose à laquelle elles s'unissent ; l'aspect de
la brique, s'il est posé, couvre ses faces restées neutres. Une brique ne porte
plus de couleur : elle référence un aspect de la bibliothèque. Ils se
choisissent dans les modes Étapes et Recette ; le panneau Aspects (la palette,
dans la barre du bas) les crée, les règle en teinte, saturation et luminosité,
et les supprime, et les rendus se reteignent aussitôt.

## Procédures

Une procédure est un script [Rhai](https://rhai.rs) rangé sur le disque, qui
fabrique une pièce à partir de paramètres. La visserie ISO, portée de MeshCraft,
est fournie : vis, écrou, rondelle, tige filetée (pleine ou en tube, pied
chanfreiné ou noyé pour un embout fileté), goujon, et le taraudage, volume d'un
trou taraudé à soustraire. Tailles M2 à M24 et M35×2, M40×1,5 (sorties
d'échappement de cylindres 50 cm³), ou filet réglé à la main (diamètre, pas,
profondeur, sommet, gorge) ; filet taillé par anneaux ou, comme dans MeshCraft,
par soustraction d'un outil de coupe hélicoïdal. Son en-tête déclare ses
paramètres (nombre, entier, choix, profil ; un paramètre peut ne compter que selon la
valeur d'un autre), et le script écrit ses cotes en millimètres ; une échelle en
base 10 les convertit en unités (×0,01 par défaut : un goujon de 6 mm sort avec
un rayon de 0,03).

Le mode **Procédures** en donne la liste et, pour la choisie, ses paramètres
d'essai, son échelle, son diagnostic (triangles, volume, boîte, ou l'erreur et
sa ligne) et son script ; le mode **Aperçu** montre sa pièce en 3D, recalculée
en fond à chaque changement.

Dans la **Recette**, une procédure est une primitive comme une autre : une
nouvelle chose ou une ligne ajoutée peut en être une (soustraire un taraudage,
unir un embout fileté). Son script est copié dans la brique, qui reste autonome ;
l'atelier de la ligne règle ses paramètres, son unité et son aspect, et propose
« Mettre à jour » quand la bibliothèque en a une autre version. Le calcul retient
chaque étape par son empreinte : seule l'étape changée et ce qui l'utilise se
recalculent.

**Profils.** Un profil est un contour 2D, en millimètres, fait de segments
droits et de courbes de Bézier, ouvert ou fermé. Le panneau **Profils** tient
la bibliothèque (cercle, ellipse, rectangle, rectangle arrondi et oblong au
départ ; Nouveau, Copier, Supprimer) ; le mode **Profil** l'édite sur une
grille aimantée : glisser les points et les poignées, toucher un segment pour
le courber, le redresser ou y insérer un point (en deux temps : un point creux
qu'on glisse le long du segment, ou qu'on place par un curseur et sa distance
en mm depuis le début du segment, puis *Insérer*), champs pour les cotes
exactes, Enregistrer ou Abandonner. Fermé, l'intérieur du profil est teinté et
son aire s'affiche à côté du choix fermé / ouvert ; ouvert, un anneau marque
son arrivée, même quand elle revient sur le départ. Ouvert, un profil peut
faire plusieurs lignes (des tracés) : *Supprimer le segment* coupe un tracé en
deux, ou ouvre sa boucle, et *Retirer avec ses segments* enlève un point avec
ses deux segments. Fermé, chaque tracé est un contour, et un contour posé dans
un autre y fait un trou (règle pair-impair : la teinte et l'aire en tiennent
compte) ; *Ajouter au profil*, dans la rubrique Forme, pose la forme réglée
comme un tracé de plus ; une procédure reçoit tous les contours par le nom de
son paramètre suivi de `_contours`, et `extruder(section_contours, 5)` perce
la pièce. Une procédure reçoit un profil par un paramètre
`profil`, découpé en points selon le niveau de détail (3.20 : chaque courbe
selon une tolérance, une part de la taille du profil, d'autant moins de points
qu'elle est petite ou peu courbée)
(`reechantillonner`, `extruder`, `accorder`, `melanger`, `lofter` ;
procédures de départ « Extrusion de profil » et « Transition », qui passe d'un
profil à un autre le long de Y, tronçons droits aux deux bouts, sommets gardés
et sans torsion). La brique garde la copie des profils qu'elle utilise, et la Recette
propose « Mettre à jour le profil » quand la bibliothèque en a changé. À côté
d'une cellule Profil, l'Aperçu suit le profil pendant qu'on le retouche.
Dans l'éditeur, un doigt déplace la vue et deux la zooment. La rubrique
Forme remplace le contour par une forme cotée : cercle (diamètre), ellipse,
rectangle (avec rayon d'angle), oblong, polygone régulier (côtés, diamètre),
centrée sur l'origine, sur le centre de la vue ou sur un point donné. Une photo du
dossier `Briques/calques` se pose en calque sous le profil : on la cale en
touchant deux points dont on donne la distance réelle (avec, au choix, ces deux
points remis à l'horizontale et le premier sur l'origine), puis on règle son
opacité, on la déplace, on la tourne, on la retourne (Miroir) ; son réglage
reste dans le fichier du profil.
Chaque point qu'une courbe touche a un type (2.00), choisi dans sa rubrique :
Libre (poignées indépendantes, pour les angles), Lisse (poignées alignées ;
tirer l'une fait tourner l'autre, et contre un segment droit la poignée le
prolonge), Symétrique (alignées et de même longueur) ou Auto (poignées
calculées d'après les points voisins ; en tirer une rend le point lisse). Les
formes posent elles-mêmes les types qui leur vont, un point inséré dans une
courbe est lisse (symétrique si ses poignées sont égales) et la courbe garde sa
forme, et la toile marque les types d'une lettre (L, S, A).

**Réseaux.** Un réseau est un ensemble de sommets 3D reliés par des arêtes, en
millimètres, chaque sommet avec un rayon de cintrage ; il servira de chemin aux
tubulures. Sa bibliothèque est dans le panneau **Profils et réseaux** (coude et
collecteur au départ). Le mode **Réseau** l'édite en 3D : sol quadrillé, arêtes
et sommets (les bouts libres en carré) ; on glisse un sommet à plat, ou le long
d'un axe par les flèches X, Y, Z du sommet choisi, aimanté sur la grille ;
Prolonger ajoute un sommet un pas plus loin dans le prolongement, Relier à…,
Couper l'arête, Supprimer ; champs pour le nom, la place et le cintrage.
L'atelier s'ouvre sur le nom du réseau ; modifié, il passe en accent, entre une
disquette qui l'enregistre et une flèche de retour qui abandonne les
modifications ; les notes d'aide sont à la fin de l'atelier. L'atelier du
mode Profil a le même en-tête.
Chaque cellule Réseau choisit sa vue : 3D, Iso (la caméra en isométrie), ou
une vue d'axe orthogonale, Côté (XY), Dessus (XZ) ou Face (ZY), où un doigt
déplace la vue, deux la zooment, et où un sommet glisse dans le plan ; en
partageant la cellule on compose plusieurs vues d'un même réseau. Le choix de
la vue est posé dans le coin haut gauche de la vue, le pas de grille dans son
coin bas droit (de même dans la toile du mode Profil, où l'icône Recadrer
passe aussi dans le coin haut droit). Chaque plan
reçoit sa photo en calque, calée et réglée comme celle des profils, gardée
dans le fichier du réseau.
Une procédure reçoit un réseau par un paramètre `reseau` ; la procédure de
départ « Tubulure » y balaie un profil (`tubulure`, `balayer`) : coudes cintrés
ou en onglet, passage et piquages aux nœuds, rotule là où aucune paire
d'arêtes n'est alignée, creuse avec un profil intérieur. À côté d'une cellule
Réseau, l'Aperçu suit le réseau pendant qu'on le retouche.

**Courbes lisses** (6.30). Un coude (un sommet de degré 2) est soit un coude
ordinaire, cintré à son rayon ou vif en onglet, soit **lisse** : le chemin y
passe en courbe, sans cassure. Le choix Coude · Lisse est dans l'atelier du
sommet ; « Lisser tous les coudes », quand rien n'est choisi, les rend tous
lisses. Il suffit de poser quelques points, sur la photo d'un calque par
exemple : la courbe passe par eux. Chaque arête qui touche un sommet lisse
devient une courbe (Hermite cubique) ; au sommet lisse, sa tangente est celle
de la parabole qui passe par lui et ses deux voisins ; à un bout libre, à un
nœud ou à un coude ordinaire, elle arrive sans courbure. Une arête entre deux
sommets qui ne sont pas lisses reste droite. Prolonger depuis le bout d'un
chemin lisse continue la courbe, tangente ; Couper une arête courbe pose le
nouveau sommet sur la courbe, lisse. La tubulure suit les courbes, découpées
selon le niveau de détail. Dans le fichier, `lisse oui` suit les cotes du
sommet ; pour le pilote : `reseau-lisse [oui|non|tout]`. Près d'une courbe,
un coude ordinaire cintré manque de place : les arêtes de la courbe y sont
découpées court.

**Construction en calque** (6.40). Une cellule Réseau peut montrer derrière
le réseau la construction de son verse, translucide : le lien « Construction
en calque » de l'atelier la fait paraître, l'opacité se choisit (20, 35, 50,
75 ou 100 %), « Masquer » la retire. Elle se voit dans toutes les vues, 3D,
Iso, Côté, Dessus et Face. **Repère sur un slot** : les slots de la
construction paraissent dans la vue ; celui qu'on touche vient sur l'origine
du réseau, axes alignés, et la construction se range autour. C'est le slot
qui portera la brique tirée du réseau : une brique dont un slot est à son
origine, sans rotation, s'y accroche exactement là où le réseau a été tracé
(un pot d'échappement sur la sortie du cylindre, par exemple). « Origine »
revient au repère de la construction ; pour une cellule qui ne montre qu'une
brique, à l'origine de cette brique, celle de ses étapes et de ses slots
(6.40.1). Le réglage appartient à la cellule et
se garde avec l'espace ; pour le pilote : `reseau-fond [oui|non | <%> |
origine | slots | slot <n>]`.

**Balayage à sections** (6.50). La procédure de départ **Balayage** fait
suivre à un profil le chemin d'un réseau sans nœud (une seule chaîne, ouverte
ou en boucle), sa section changeant en route : un pot d'échappement, le
volume de défonce d'un transfert, une pipe d'admission. Ses paramètres : le
réseau, la **section de base** et l'**épaisseur**. Les autres sections sont
portées par le réseau : dans l'atelier du mode Réseau, quand rien n'est
choisi, « Ajouter une section » en pose une au milieu du plus grand
intervalle libre ; chacune a sa place en % de la longueur du chemin, son
profil (toucher son nom ouvre la liste des profils fermés) et son échelle,
qui permet d'utiliser un seul cercle à tous les diamètres. Ce ne sont que des
renvois aux profils de la bibliothèque (`section = 35 pf-cercle 2.1` dans le
fichier du réseau). La vue dessine chaque section à sa place sur la courbe.
La section de base tient les deux bouts, sauf si une section est posée à 0 ou
100 %. Le paramètre **raccord** (6.50.1) dit comment le profil passe d'une
section à l'autre : **lisse**, une courbe par toutes les sections, à pente
continue et sans dépasser ses voisines (interpolation monotone), ou **droit**,
des cônes d'une section à la suivante, comme un pot en tôle roulée. Le mélange
en S de la 6.50 remettait la paroi à plat sur chaque section : un bourrelet à
chacune. **Rotation** (6.60) : chaque section a aussi un angle autour du
chemin (troisième champ de sa ligne, en degrés), et le paramètre rotation de
la procédure oriente la section de base ; le profil tourne en route d'une
section à l'autre, raccordé comme sa forme (une fenêtre de transfert qui
pivote, un ovale qui se couche). À 0°, l'axe y du profil part vers le haut
(Y), ou vers Z si le chemin part à la verticale, puis suit le chemin sans
vriller. La vue dessine chaque section tournée comme le balayage la pose. Dans
l'atelier (6.60.1), une ligne par section : son numéro, son profil (le toucher
ouvre la liste), ses trois champs % · échelle · ° et la corbeille. Courbes
lisses et cintrages sont suivis, sans vriller. Épaisseur 0 : un volume plein ;
plus : un tube creux, ouvert aux bouts, chaque section rétrécie de
l'épaisseur (juste pour les formes arrondies ; une forme très creusée peut se
replier). Les profils des sections sont copiés dans la brique avec le réseau,
et la Recette les suit. Pour le pilote : `reseau-section [ajouter [% [profil
[échelle [rotation]]]] | <n> <%|profil|echelle|rotation> <valeur> | retirer
<n>]`. Une procédure
de départ ajoutée par une version s'installe une fois si son fichier manque
(le registre `procedures/.depart` garde celles déjà offertes).

**Longueur des réseaux** (6.70). Sous le nom du réseau, l'atelier dit toujours
ses sommets, ses arêtes et sa longueur, celle que suivent la tubulure et le
balayage : le long des courbes lisses, et par l'arc dans les coudes cintrés
(le panneau et l'arête choisie la mesurent de même). Pour un réseau en
chaîne, le sommet choisi dit sa place le long du chemin, en mm depuis le
départ et en % : le pourcentage qu'attendent les sections du balayage (au
milieu de l'arc pour un coude cintré).

**Construction en calque sous un profil** (6.80). Comme dans l'éditeur de
réseau (6.40), l'atelier du mode Profil propose « Construction en calque » quand
le verse de la cellule montre une construction ou une brique : elle se dessine
translucide sous la grille et le contour, en projection orthogonale, à
l'échelle du profil (en mm). On choisit le plan où se dessine le profil :
**XZ · extrusion** (x → X, y → Z, comme `extruder`), **XY · révolution** (x →
X, y → Y, comme la révolution autour de Y) ou **ZY** (x → Z, y → Y) ; puis son
opacité et son repère, l'origine ou un slot à toucher sur la toile (une brique
seule prend son origine CSG). Le réglage appartient à la cellule, pas au
profil ; la photo en calque reste possible par-dessus. Pour le pilote :
`profil-fond [oui|non | <%> | xz|xy|zy | renverser | origine | slots | slot <n>]`.
Le plan choisi, touché une deuxième fois, se **renverse** (6.80.1) : vu de
l'autre côté, Y restant en haut. XZ, vu de dessous à l'endroit (l'œil du côté
−Y), devient la vue de dessus de l'éditeur de réseau (y → −Z) ; XY donne x →
−X, ZY x → −Z. Ce n'est qu'une vue : un profil dessiné sur un plan renversé
ressort en miroir de la procédure, sauf si la brique est posée retournée,
ce que rappelle une note.

**Plan d'une section** (6.90). Le balayage ne pose pas le profil dans un plan
fixe, mais en travers du chemin, à sa place sur le réseau. Le quatrième plan,
**Section**, prend exactement ce repère : on choisit le réseau (son nom,
touché, ouvre la liste) puis la place, **Départ**, l'une de ses sections ou
**Arrivée**. La toile est alors centrée sur le point du chemin, x et y du
profil orientés comme le balayage les prend (y vers le haut à 0°, tourné de
la rotation de la section) et à son échelle : ce qu'on dessine tombe là où le
balayage posera la section. La construction y est dans le repère du réseau :
l'origine, ou le slot choisi, comme le calque du mode Réseau. Au départ et à
l'arrivée, la section de base est prise sans rotation (le paramètre rotation
de la procédure n'est pas connu ici). Pour le pilote : `profil-fond section
[<réseau>]` et `profil-fond place <depart|arrivee|n|p%>` (une place en %
quelconque, sans rotation ni échelle).

## Les données

Tout est en texte lisible, un fichier par objet, dans `/sdcard/Briques` :

    espace.txt                        cellules, verses (assemblages libres), caméras
    briques/<id>.brique               une brique : arbre CSG et slots
    meca/slots/<id>.slot              un type de slot
    meca/liaisons/<id>.liaison        une liaison et ses degrés de liberté
    constructions/<id>.construction   un assemblage, autonome
    aspects/<id>.aspect               un aspect de faces : couleur, brillance
    palette.txt                       les couleurs de sélection rapide du panneau Aspects
    procedures/<id>.procedure         une procédure : script Rhai et ses paramètres
    profils/<id>.profil               un profil 2D : segments droits et courbes de Bézier
    reseaux/<id>.reseau               un réseau 3D : sommets et arêtes
    maillages/<id>.maillage           un maillage à nettoyer, en mm (5.10)
    brouillons/                       les constructions en cours de modification
    import/                           les fichiers OBJ à importer, les niveaux exportés
    corbeille/                        ce qui a été supprimé, récupérable

Une construction embarque la copie de ses briques et de la mécanique qu'elle
utilise : elle se suffit à elle-même. Le format est décrit dans
[docs/format-interne.md](docs/format-interne.md).

Quand une brique posée a changé dans le catalogue (3.30), la Nomenclature le
signale sous sa ligne, avec « Mettre à jour » (et « Tout mettre à jour » s'il y
en a plusieurs) : la copie embarquée est remplacée, les poses ne bougent pas et
la construction passe en brouillon. Une brique dont un slot a disparu, ou changé
de type, de position, d'orientation ou de répétitions, garde sa copie, et la
Nomenclature dit pourquoi ; un slot ajouté ne gêne pas. Un assemblage libre suit
toujours le catalogue de lui-même.

## Construire

Briques se construit **sur Android même**, dans Termux, sans ordinateur ni
Android Studio :

    bash build.sh            # produit dist/briques.apk
    bash build.sh install    # puis ouvre l'installeur

Le script vérifie les outils nécessaires (Rust, zipalign, apksigner, JDK…) et
indique les paquets à installer. Le [tutoriel](docs/tutoriel.md) détaille toute
la chaîne. Dépendances Rust : [fontdue](https://crates.io/crates/fontdue) pour
le texte, [boolmesh](https://crates.io/crates/boolmesh) pour les opérations
booléennes, [rhai](https://crates.io/crates/rhai) pour les procédures ; le rendu est en OpenGL ES, l'interface est faite maison.

## Pilotage

L'application peut être pilotée depuis Debian (proot) sur la même tablette :
`passerelle/briques-pilote` envoie des commandes (état, capture d'écran,
toucher, glisser, commandes propres à chaque mode). C'est ainsi qu'elle est
testée pendant le développement. Voir [passerelle/LISEZMOI.md](passerelle/LISEZMOI.md).

## Origine

Briques est tirée de [Templapp](https://github.com/s1pierro/templapp), un
modèle d'application Android en Rust. Ses notions (briques CSG, slots, méca,
constructions) viennent de [rBang](https://github.com/s1pierro/briques),
assembleur de briques en JavaScript ; depuis la 0.39, Briques en est
indépendante et n'en garde que l'exemple de certains traitements.

## Licence

[PolyForm Noncommercial 1.0.0](LICENSE.md) — usage non commercial.
