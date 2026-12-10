# language: fr
Fonctionnalité: Pseudonymisation de textes en ligne de commande
  Le binaire jaqen lit sur l'entrée standard un JSON {"texts": [...]} et écrit sur la sortie standard un JSON
  {"version": ..., "texts": [{"pseudonymized": ..., "typed": ...}, ...]}.
  « pseudonymized » remplace chaque donnée détectée par un pseudonyme stable ; « typed » la remplace par son type,
  sans dépendre d'aucune clé. Une entrée invalide ou un magasin inutilisable ne produit aucune sortie.
  Les valeurs « canari » des exemples sont inventées pour ne désigner personne.

  Contexte:
    Étant donné un répertoire de données neuf

  Règle: Une donnée détectée est pseudonymisée et remplacée par son type dans la version typée

    Scénario: Un texte avec une adresse e-mail et un téléphone reçoit ses pseudonymes, sa version typée et la version du détecteur
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["Contact : ylwenna.kervadec@canary-mail.fr, tél 06 41 27 83 95."]}
        """
      Alors la sortie contient 1 texte
      Et le texte 1 pseudonymisé ne contient ni "ylwenna.kervadec@canary-mail.fr" ni "06 41 27 83 95"
      Et le texte 1 pseudonymisé est celui que donne le remplacement de la bibliothèque
      Et le texte 1 typé vaut "Contact : EMAIL, tél PHONE."
      Et la version est celle du crate jaqen

    Scénario: Un nom après une civilité est typé, un nom sans civilité hors dictionnaire ne l'est pas
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["Appeler Mme Ylwenna Kervadec au 06 41 27 83 95", "Appeler Ylwenna Kervadec demain"]}
        """
      Alors le texte 1 typé vaut "Appeler Mme PERSON_NAME au PHONE"
      Et le texte 2 typé vaut "Appeler Ylwenna Kervadec demain"

    Scénario: Un texte sans donnée personnelle reste identique dans les deux versions
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["Le déploiement du service est terminé."]}
        """
      Alors le texte 1 pseudonymisé vaut "Le déploiement du service est terminé."
      Et le texte 1 typé vaut "Le déploiement du service est terminé."

  Règle: La sortie garde la longueur et l'ordre de l'entrée

    Scénario: Trois textes, dont un vide, ressortent dans le même ordre
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["écrire à ylwenna.kervadec@canary-mail.fr", "", "appeler le 06 41 27 83 95"]}
        """
      Alors la sortie contient 3 textes
      Et le texte 1 typé vaut "écrire à EMAIL"
      Et le texte 2 typé vaut ""
      Et le texte 2 pseudonymisé vaut ""
      Et le texte 3 typé vaut "appeler le PHONE"

    Scénario: Une liste vide donne une liste vide
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": []}
        """
      Alors la sortie contient 0 texte
      Et la version est celle du crate jaqen

    Scénario: La même adresse écrite deux fois dans un lot reçoit le même pseudonyme
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["ylwenna.kervadec@canary-mail.fr", "écrire à ylwenna.kervadec@canary-mail.fr"]}
        """
      Alors le texte 2 pseudonymisé se termine par le texte 1 pseudonymisé

  Règle: La version typée ne dépend d'aucune clé

    Scénario: Deux postes aux secrets différents donnent des pseudonymes différents mais la même version typée
      Étant donné un second poste avec son propre répertoire de données
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["Contact : ylwenna.kervadec@canary-mail.fr, tél 06 41 27 83 95."]}
        """
      Et l'outil local envoie la même entrée au second poste
      Alors le texte 1 pseudonymisé du second poste diffère de celui du premier
      Et le texte 1 typé du second poste est celui du premier

  Règle: Une entrée invalide ou un magasin inutilisable échoue sans rien écrire sur la sortie standard

    Plan du Scénario: L'entrée <entrée> est refusée avec un message
      Quand l'outil local envoie sur l'entrée standard l'entrée brute <entrée>
      Alors l'exécution échoue avec un message et sans sortie

      Exemples:
        | entrée                  |
        | pas du json             |
        | {}                      |
        | []                      |
        | {"texts": 1}            |
        | {"texts": ["a", 2]}     |
        | {"texts": null}         |

    Plan du Scénario: Une entrée refusée ne recopie pas sa valeur personnelle dans le message
      Quand l'outil local envoie sur l'entrée standard l'entrée brute <entrée>
      Alors l'exécution échoue avec un message et sans sortie
      Et le message ne contient pas "<valeur>"

      Exemples:
        | entrée                                         | valeur                          |
        | {"texts": "ylwenna.kervadec@canary-mail.fr"}   | ylwenna.kervadec@canary-mail.fr |
        | "ylwenna.kervadec@canary-mail.fr"              | ylwenna.kervadec@canary-mail.fr |
        | {"texts": ["ok", 33641278395]}                 | 33641278395                     |

    Scénario: Un magasin sans son secret refuse de servir et oriente vers le répertoire de données
      Étant donné un magasin dont le secret a disparu
      Quand l'outil local envoie sur l'entrée standard l'entrée brute {"texts": ["a"]}
      Alors l'exécution échoue avec un message et sans sortie
      Et le message conseille "JAQEN_DATA_DIR"

    Scénario: Un magasin qui tombe en cours de passage fait échouer tout le passage
      Étant donné une table de correspondance qui devient inaccessible après le premier texte
      Quand l'outil local envoie sur l'entrée standard :
        """
        {"texts": ["a@canary-mail.fr", "b@canary-mail.fr", "c@canary-mail.fr"]}
        """
      Alors l'exécution échoue avec un message et sans sortie
      Et le message ne contient pas "canary-mail.fr"
