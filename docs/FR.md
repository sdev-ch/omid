# Ømid / ØMP — synthèse française
Ømid signifie Zero Middleman. Projet original SDEV/AIO (ingénierie humaine, augmentée par IA, open source), dépôt officiel https://github.com/sdev-ch/omid, version 0.1.0 en développement. Premier commit daté par GitHub du 26 décembre 2026 à 22:04:41 UTC. Le protocole ØMP est une famille applicative, non un nouveau chiffrement.

Le principe : multiplier les chemins directs, jamais les intermédiaires applicatifs. Identité locale, TLS mutuel, registre de réception, numéros de séquence, jeton de rattachement, découverte in-band de nouveaux chemins et reprise bornée sur des adresses déjà authentifiées. La v3 a été validée sur des sockets locaux Windows/Linux. La récupération du dernier socket fait l'objet d'une nouvelle validation. Le code Web utilise des invitations signées échangées manuellement. Aucun serveur de relais ou de signalisation obligatoire.

La nouvelle distribution combinée est sous AGPL v3 uniquement, sans retirer les droits MIT historiques. Les mentions d'origine AIO/SDEV sont conservées. La licence ne protège pas l'idée abstraite, ni ne garantit une première mondiale. Pas de brevet ou marque enregistrée revendiqués.

Limites : pas de disponibilité universelle derrière NAT, pas d'anonymat IP, pas de livraison hors ligne, pas encore de conversation native duplex ni de tests physiques de migration Wi-Fi/5G. La prochaine priorité est un produit utilisable, validé, accessible et documenté. Lire INDEX.md pour reprendre le développement sans conversation privée.

Le cycle de conversation directe ajoute un échange bidirectionnel applicatif: le connecteur interroge périodiquement le contact, lequel peut répondre sans ouvrir une connexion inverse. Le profil chat utilise les mécanismes de rattachement, de croissance et de récupération ØMP v3. Validation de ce cycle via CI; pas encore de GUI ni de duplex média.

Priorité Android et Web. Le premier APK de test embarque deux profils distincts : le client WebRTC et le moteur Rust ØMP via JNI. Le test Rust local exécute réellement le moteur ; le test terrain échange deux messages fixes entre appareils authentifiés. L'APK debug n'est pas une version de production. Voir ANDROID-WEB-FIELD.md pour les étapes et les limites.
