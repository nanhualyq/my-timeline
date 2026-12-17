## ADDED Requirements

### Requirement: A row shows the translated title and excerpt when available

When a translation exists for an entry's current title and excerpt, the row
SHALL display the translated title and excerpt in place of the originals; when
no translation exists, the row SHALL display the original texts as before.
The row SHALL NOT show one of the two fields translated while the other shows
its original.

#### Scenario: A translated entry's row

- **WHEN** an entry with a stored translation is listed
- **THEN** its row shows the translated title and the translated excerpt

#### Scenario: An entry with no translation

- **WHEN** an entry with no stored translation is listed
- **THEN** its row shows the original title and excerpt, indistinguishable
  from a row before this capability existed

#### Scenario: The translation arrives after the row was listed

- **WHEN** a translation is stored for an entry already shown untranslated,
  and the list is next loaded
- **THEN** both the title and the excerpt of that row show the translated text
  together
