# Idle Master 2.0.0-alpha.2

## Français · Essai sans compte

1. Extrayez tout dans un nouveau dossier. Laissez le moteur et la bibliothèque Steamworks à côté de l’application. Lancez idle-master-desktop (.exe sous Windows). Cette alpha est non signée.
2. Choisissez Français, puis **Session Steam → Simulation hors ligne**. Sélectionnez **3 min** et cliquez sur **Simulation hors ligne**. Aucun compte, jeu ou accès réseau n’est nécessaire pour ce scénario. La bibliothèque Steamworks doit être présente.
3. Vérifiez les trois jeux fictifs, un jeu privé exclu et un compteur inconnu. Cliquez sur **Simuler**. Solar Drift conserve 4 cartes pendant 180 secondes virtuelles puis Skyline Valley prend le relais. Les compteurs évoluent en accéléré. Le premier jeu doit afficher « Bloqué » dans Diagnostics. Vérifiez aussi **Sauter** puis **Arrêter**.
4. Actualisez pour recharger la liste complète. Les filtres modifient seulement l’affichage. **Sélectionner les résultats** limite le prochain passage. Utilisez la flèche pour placer un jeu en tête et le signe moins pour l’exclure. Une actualisation conserve les exclusions dans la session. Le lancement réduit la liste aux jeux choisis. Le bouton graphique ouvre les statistiques et la roue dentée les réglages.
5. Le tri par rendement utilise les observations récentes de cette session et place les jeux bloqués en dernier. Les baisses du compteur ne prouvent pas la réception d’un objet. L’estimation apparaît après trois baisses cumulées. Le changement de source efface les observations. La langue, le délai (120 minutes par défaut), la pause automatique et le tri sont des préférences locales. Le délai de simulation est aussi celui du mode réel. Remettez 2 h avant une utilisation normale.

### Reprendre une file interrompue

La reprise est désactivée par défaut. Pour l’essayer sans compte, choisissez **Simulation hors ligne**, ouvrez **Réglages** et cochez **Conserver la file en cas d’interruption**. Lancez une simulation, sautez le premier jeu, puis arrêtez la file pendant le deuxième. Relancez l’application ou cliquez sur **Actualiser**. Dans le même mode, relisez la liste et choisissez **Restaurer la file**. Vérifiez l’ordre des jeux, puis cliquez sur **Reprendre**. La restauration seule ne lance aucun jeu. Le délai et les statistiques redémarrent à zéro.

En mode réel, activez cette option séparément sous **Session mémorisée**. La sauvegarde contient le numéro de compte, la date et les AppID restants dans le coffre système. Elle est utilisable pendant 24 h à partir du dernier changement de jeu. Un nouveau passage la remplace. Une file terminée, la désactivation de l’option ou **Effacer la file sauvegardée** la suppriment. L’expiration seule interdit la reprise sans supprimer immédiatement les données. Les sessions temporaires et C# sont exclues. La simulation utilise un fichier séparé avec des numéros fictifs.

Si l’installation paraît incomplète, extrayez tous les fichiers ensemble puis cliquez sur **Vérifier les fichiers**. Le contrôle vérifie la présence et la taille non nulle du moteur et de la bibliothèque Steamworks.

## English · Offline check

1. Extract the unsigned archive into a fresh directory. Keep both binaries and Steamworks together. Launch idle-master-desktop (.exe on Windows).
2. Choose English, **Steam session → Offline simulation**, **3 min**, then **Offline simulation**. Expect three sample games, one private exclusion and one unknown counter. No account, network or live play is involved.
3. Choose **Simulate**. Solar Drift stalls at 4 after 180 virtual seconds. Skyline Valley follows. Exercise **Skip** and **Stop**. In a terminal, idle-master-cli simulate runs the accelerated pass without the GUI.
4. Refresh to reload the full list. Filtering changes visibility only. **Select matches** restricts the next run. Pin with the up arrow or exclude with minus. Exclusions survive refresh within a session. Running narrows the list to selected games. Use the chart for per-game results and the gear for settings.
5. Recent yield ranks games by the latest observed rate in memory and moves stalled games back. Estimated hours require at least three observed drops. Counts are not inventory confirmations. Changing source clears observations. Language, timeout, auto-pause and ordering are local preferences. Reset the shared timeout to 2 hours after testing.

### Resume an interrupted queue

Recovery is off by default. Choose **Offline simulation**, open **Settings** and enable **Save the queue if interrupted**. Run a simulation, skip the first game and stop during the second one. Restart the app or refresh the preview in the same mode. Choose **Restore queue**, review the remaining games, then choose **Resume**. Restoring alone starts no games. Timers and statistics start over.

For live use, enable recovery separately under **Saved session**. The system vault protects the account number, timestamp and remaining AppIDs. A snapshot is valid for 24 hours after the last game boundary. A new run replaces it. Completion, disabling recovery or **Delete saved queue** clears it. Expiration prevents reuse without immediate physical deletion. Temporary and legacy sessions are excluded. Simulation uses a separate file with synthetic IDs.

For an incomplete installation extract the whole archive and choose **Check files**. This checks that the engine and Steamworks library are present and nonempty.

## Live mode limitations

Live validation is separate. Only start a real queue deliberately. Steam determines drops. The OS lock prevents simultaneous live Rust queues and single-game tests for one system user. The empty lock file can remain in the home directory. It does not prevent the C# client from running. Other game detection is best effort. Unknown installations are omitted from both installation filters. A detected conflict releases the worker and rechecks the game after the conflict clears. Network timeouts, connection failures and HTTP 502–504 are retried after 2 and 6 seconds. Authentication failures, unavailable privacy and a lost worker stop the pass. There is no unattended restart after a crash. A new preview may be needed. See README.md for account and platform requirements.
