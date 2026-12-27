# Ømid — premier essai en quatre étapes
Développé par [SDEV](https://sdev.ch), label d'ingénierie [AIO](https://io.sdev.ch). Version de développement 0.1.0, AGPL v3.

1. Ouvrez [Ømid Web](https://sdev-ch.github.io/omid/) sur l'appareil A et sur B, ou utilisez le mode WebRTC de l'APK correspondant. Même Wi-Fi, deux appareils actifs, identités de test. Sur A choisissez Texte puis Créer une invitation. Copiez le code complet et transmettez-le à B par un canal privé choisi par vous. B ne crée pas d'autre invitation.
2. Sur B collez le code dans Invitation / réponse reçue, puis Vérifier et connecter. Comparez l'empreinte complète affichée avec l'empreinte locale de A, via un canal indépendant de confiance. Cochez la confirmation seulement en cas de correspondance exacte, puis Confirmer et continuer.
3. Sur B copiez la réponse générée et renvoyez-la à A. Sur A collez cette réponse, vérifiez et comparez de la même façon l'empreinte de B, puis confirmez.
4. Attendez Canal direct ouvert sur les deux appareils. Envoyez un message de chaque côté. Pour audio ou vidéo, réinitialisez puis recommencez en choisissant le mode voulu. Le passage en arrière-plan Android peut interrompre les médias : privilégiez deux appareils au premier plan.

Si le délai de dix minutes expire, réinitialisez les deux appareils et recommencez. Le Wi-Fi peut isoler les clients, et les réseaux mobiles peuvent empêcher une connexion directe. Aucun relais automatique. Le laboratoire Split et le mode Rust sont des tests distincts ; ne les utilisez pas pour le premier essai. Le scanner caméra/son n'est pas disponible. Ne publiez jamais vos invitations, empreintes ou adresses réseau. Pas de conversations sensibles avant audit indépendant.

Téléchargements : [GitHub Releases](https://github.com/sdev-ch/omid/releases). Les versions APK et Web doivent correspondre. Un APK debug peut nécessiter l'autorisation d'installation depuis le navigateur ou gestionnaire de fichiers. Si Android refuse la mise à jour à cause d'une signature debug différente, ne désinstallez pas sans accepter la perte des identités locales.

Lien direct vers le premier APK vérifié (ancien thème) : https://github.com/sdev-ch/omid/releases/download/v0.1.0-field-ee2c62a/omid-0.1.0-android-debug.apk . La révision bleu 2027 sera distinctement identifiée, uniquement après ses propres validations.
