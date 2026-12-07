# Premiers pas sous Windows

1. Télécharge le ZIP Windows x64 depuis la [dernière version](https://github.com/asalemo/idle_master_extended_updated/releases/latest) et extrais-le entièrement.
2. Connecte-toi au client Steam, puis lance `IdleMasterExtended.exe`. Choisis la connexion Steam ou la saisie manuelle.
3. Si tu veux réutiliser la session, coche **Mémoriser la session Steam sur ce PC** avant de te connecter. Windows chiffre la copie locale. Idle Master la vérifie au démarrage et l’efface quand tu te déconnectes.
4. Dans les réglages, choisis la langue, puis redémarre Idle Master.

La file affiche les jeux actifs, en attente ou reportés. Les jeux marqués **privés** dans Steam sont ignorés après vérification. Le menu **Diagnostics** donne leur nom et leur AppID.

## Filtrer la file et vérifier les cartes restantes

1. Après la lecture des badges, ouvre **Fichier → File de jeux** et coche **Jeux possédés et non installés**. Steam doit confirmer que tu possèdes le jeu et que son badge indique au moins une carte restante. Les jeux associés à une bibliothèque Steam déconnectée sont écartés, car leur état d’installation ne peut pas être vérifié.
2. Ouvre **Fichier → Cartes restantes** pour voir la miniature, le dernier compteur confirmé et l’état connu. Les jeux arrivés à zéro disparaissent de la vue. Un jeu privé peut apparaître avec son motif et reste exclu de la file automatique.
3. Compare le compteur au badge du jeu dans Steam. Si une lecture échoue, vérifie le dernier compteur confirmé. Une rotation indique pendant combien de temps le compteur est resté inchangé. La raison pour laquelle Steam n’a pas attribué de carte peut rester inconnue.

<a name="tester-le-compteur-de-cartes-dans-la-rc8"></a>
<a name="tester-la-file-de-jeux-de-la-rc8"></a>
<a name="comparer-le-badge-steam-et-vérifier-la-rotation-automatique-en-trois-minutes"></a>

Pour tester le compteur et la rotation, règle le délai à **3 minutes**, lance la file avec un seul jeu actif et au moins un autre en attente, puis compare le nombre de cartes restantes au badge Steam. Si le compteur reste stable, consulte l’heure et la durée de la rotation dans Diagnostics. Le réglage par défaut est de **120 minutes**.

Relève le titre, son AppID, les deux compteurs, l’heure de la dernière lecture confirmée et le jeu suivant.
