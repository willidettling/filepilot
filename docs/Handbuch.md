# FilePilot · Kurzanleitung

## Sicher ausprobieren

Entpacken Sie die ZIP-Datei. Öffnen Sie **FilePilot.exe** und klicken Sie auf **Ordner auswählen**. Zum Üben wählen Sie **collection** aus dem entpackten Paket. Der Ordner enthält sechs Bilder und zwei weitere Dateien. Der Name „Protected“ allein schützt keinen Ordner.

Öffnen Sie **Einstellungen → Ordner schützen** und wählen Sie **Protected**. Geschützte Dateien bleiben sichtbar. FilePilot überspringt sie bei Änderungen. Unter **Einstellungen** lassen sich auch Schrift, Bildgröße, Spalten und Sprache ändern.

## Fotos finden

1. Klicken Sie auf **Duplikate**. FilePilot vergleicht lokal verfügbare Inhalte. Warten Sie, bis die Suche fertig ist.
2. Wählen Sie **Filter → Endungen**. Klicken Sie auf **jpg** und **png**, dann auf **Treffer anzeigen**. Dabei ändern sich keine Dateinamen.
3. Bei eigenen Fotos können Sie **Geändert** anklicken, bis **Aufnahme** erscheint. Mit **< 2020** sehen Sie nur Fotos mit einem Aufnahmedatum vor 2020. Die Übungsbilder enthalten kein Aufnahmedatum. Für sie lassen Sie den Datumsfilter weg.
4. **− Ort** blendet einen Ordner aus. **Ordner bevorzugen** empfiehlt passende Kopien aus diesem Ordner zum Behalten. Die Schaltfläche **Name** wechselt die Sortierung, der Pfeil daneben dreht die Reihenfolge um.
5. Klicken Sie eine Datei mit der rechten Maustaste an. **Details** zeigt die bekannten Kopien und den vorgeschlagenen Speicherort. **Behalten** schützt die Datei. **Kopien vormerken** prüft die Inhalte und wählt nur sichtbare zusätzliche Kopien aus.

Mehrere Endungen gelten alternativ. Verschiedene Filter gelten gemeinsam. Bei Größen geben Sie MB mit Dezimalpunkt ein, bei Daten Jahr-Monat-Tag, zum Beispiel 2019-12-31. Mit der Rücktaste entfernen Sie ein Zeichen, mit Entf den Feldinhalt. Ein Klick auf einen aktiven Filter mit × entfernt ihn. **Speichern** legt eine nummerierte Suche an. Der Stern lädt sie. **UND** und **ODER** ergänzen die aktuellen Bedingungen um die Grundbedingungen der gespeicherten Suche.

## Duplikate nach Ordner prüfen

Jede Gruppe zeigt die Anzahl der Kopien und die Größe pro Datei. Unter jedem Dateinamen steht der vollständige Pfad. Lange Pfade können Sie waagerecht verschieben oder mit **Pfad kopieren** übernehmen. Mit **Kopien** wechseln Sie die Sortierung, der Pfeil kehrt sie um. Die Gruppe bleibt zusammen.

- **Im selben Ordner** zeigt Dateien mit einer weiteren identischen Kopie im gleichen Verzeichnis. **In verschiedenen Ordnern** zeigt Gruppen mit Kopien in mehreren Verzeichnissen. Eine Gruppe kann beide Bedingungen erfüllen.
- Klicken Sie neben einer Kopie auf **Nur hier** oder wählen Sie **Ordner filtern …** und einen Ordner aus der eingelesenen Sammlung. Wechseln Sie zwischen **Innerhalb** und **Außerhalb**. Die Schaltfläche für Unterordner schaltet deren Einbeziehung um. Mit **×** entfernen Sie die Ordnerwahl.
- **Mind. 2 Treffer** verlangt mindestens zwei passende Dateien pro Gruppe nach allen Filtern. Sonst genügt ein Treffer. Weitere Kopien sind mit **Nur zum Vergleich** gekennzeichnet. Mit **Nur Treffer** blenden Sie diese Zeilen aus.
- **Alle**, Bereichsauswahl und **Kopien vormerken** berücksichtigen nur die Treffer. Bereits vorgemerkte Dateien bleiben in der Auswahl. Kontrollieren Sie diese vor dem Testlauf.

Das Wechseln des Ordnerfilters erfordert keine neue Suche. Die aufwendige Bildähnlichkeit wird erst berechnet, wenn Sie **Ähnlich** auswählen.

## Fotos in Ruhe prüfen

**Fotos prüfen** öffnet die Bilder aus den aktuellen Treffern. **Behalten** schützt das Bild. **Vormerken** legt es in die Auswahl für später. **Überspringen** lässt die Entscheidung offen.

| Taste | Wirkung |
| --- | --- |
| J oder → | Behalten |
| N oder ← | Vormerken |
| Leertaste | Überspringen |
| Strg + Z | Letzte Entscheidung zurücknehmen |
| F | Vollbild umschalten |
| Esc | Ansicht verlassen |

Mausrad zum Zoomen, gedrückte linke Maustaste zum Verschieben und Doppelklick für die Bildgröße verwenden. Auf der Startseite setzt **Fotos fortsetzen** die letzte Sitzung nach einem Neustart fort. Eine neue Fotoprüfung ersetzt die bisherige Reihenfolge. Das Behalten bleibt gespeichert. **Details → Schutz aufheben** gibt ein einzelnes geschütztes Foto wieder frei.

## Auswahl und Testlauf

Mit Strg und Klick wählen Sie mehrere Dateien aus. Mit Umschalttaste und Klick markieren Sie einen Bereich. Die Auswahl bleibt bei Filterwechseln erhalten. Prüfen Sie deshalb immer die **gesamte Auswahl**, auch wenn in der Dateiliste nur wenige Treffer zu sehen sind.

Öffnen Sie **Auswahl prüfen**. Ein Klick auf eine ausgewählte Zeile nimmt sie heraus. Unter **Organisieren** können Sie ganze Gruppen abwählen.

1. Wählen Sie **Dateien löschen …** oder drücken Sie **Entf**. FilePilot prüft die Auswahl, ohne Dateien zu ändern. Ein ✓ kennzeichnet die Dateien für den Papierkorb. Bei × steht der Grund, weshalb die Datei ausgelassen wird.
2. Sind alle Kopien ausgewählt, klicken Sie auf **Eine Kopie pro Gruppe behalten und erneut prüfen**. FilePilot nimmt die empfohlene Kopie jeder vollständig ausgewählten Gruppe aus der Auswahl. Unter **Bleibt** sehen Sie den Pfad. Um selbst eine Kopie festzulegen, brechen Sie die Prüfung ab und nehmen die gewünschte Datei aus der Auswahl.
3. Prüfen Sie die Anzahl und die Pfade. Bestätigen Sie **In den Papierkorb verschieben**.

**Abbrechen** lässt alle Dateien unverändert. Erst die abschließende Schaltfläche führt den angezeigten Vorgang aus. Bei einem Stopp können frühere Schritte bereits abgeschlossen sein. Öffnen Sie **Einstellungen → Verlauf**. Verschiebungen lassen sich dort einzeln rückgängig machen. Gelöschte Dateien stellen Sie über den Windows-Papierkorb wieder her.

## Ordnen und Speicher

**Speicher** zeigt große Ordner und bietet Suchvorschläge. Ein neuer Ordner entsteht am ersten eingebundenen Ort. Wählen Sie in der Auswahl **Kopieren**, **Verschieben** oder **Organisieren**. Prüfen Sie Ziel und Namen im Testlauf. Für Jahr und Monat verwendet FilePilot das Aufnahmedatum, ersatzweise das Änderungsdatum.

## OneDrive

FilePilot erkennt eingerichtete OneDrive-Ordner. Reine Online-Dateien werden beim Inhaltsvergleich ausgelassen. Wählen Sie sie aus und bestätigen Sie **Offline behalten**, um sie über Windows herunterzuladen. Starten Sie danach die Suche erneut.

- **Lokal freigeben** entfernt lokale Inhalte einer synchronisierten Datei. Die Cloud-Kopie bleibt erhalten.
- **In den Papierkorb verschieben** kann Dateien auch auf anderen Geräten und für andere Personen entfernen.
- Warten Sie bei unklarem Synchronisierungsstatus und prüfen Sie OneDrive im Explorer. Legen Sie vor größeren Änderungen eine unabhängige Sicherung an.
