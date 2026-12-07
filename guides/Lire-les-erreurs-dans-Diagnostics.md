# Lire Diagnostics

- **Jeu ignoré car privé** signifie que Steam marque ce titre privé. Steam n’attribue pas de cartes tant que ce réglage est actif.
- **HTTP 401** signifie que Steam a refusé la lecture de la liste des jeux privés. Si la session a expiré, reconnecte-toi. Le menu **Fichier** permet de continuer sans cette vérification pour la session en cours si elle échoue de nouveau.
- **Échec de lecture** indique que le compteur précédent n’a pas pu être confirmé. Compare-le au badge du jeu dans Steam.
- Lors d’une **rotation**, Diagnostics indique le titre, les cartes restantes et la durée sans changement.

- **Session expirée** demande une nouvelle connexion Steam. Coche **Mémoriser la session Steam sur ce PC** avant de te reconnecter si tu veux utiliser les contrôles en console.
- **Cartes restantes** affiche le dernier compteur confirmé et l’état observé. Après un échec de lecture, la valeur précédente reste visible jusqu’à ce que Steam confirme une nouvelle valeur.

Pour vérifier un jeu sans ouvrir de fenêtre, donne son AppID à la commande ci-dessous. Elle utilise la session Steam mémorisée et se termine sans lancer de jeu.

```powershell
.\IdleMasterExtended.exe --check-card-overview 745850 | ForEach-Object { $_ }
```

Pour suivre les événements sans interagir avec la fenêtre, ouvre PowerShell dans le dossier du programme et exécute :

```powershell
.\IdleMasterExtended.exe --diagnostics-console | ForEach-Object { $_ }
```

La sortie indique les événements et les AppID. Elle reste dans le terminal sauf si tu la rediriges vers un fichier.
