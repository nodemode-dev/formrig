import pytest

from rb04_helpers import REPO, load


@pytest.fixture
def i18n(tmp_path, monkeypatch):
    module = load("rb04_i18n", "setup/i18n.py")
    src = tmp_path / "frontend" / "src"
    tables = src / "ui" / "i18n"
    tables.mkdir(parents=True)
    monkeypatch.setattr(module, "SRC", src)
    monkeypatch.setattr(module, "TABLES", tables)
    return module


def source(i18n, rel, text):
    path = i18n.SRC / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def table(i18n, code, rows):
    body = "\n".join(f'  "{k}": "{v}",' for k, v in rows.items())
    (i18n.TABLES / f"{code}.ts").write_text(f"export const {code.replace('-', '')}: Record<string, string> = {{\n{body}\n}};\n", encoding="utf-8")


def test_unescape_resolves_known_escapes_and_keeps_unknown_ones(i18n):
    assert i18n.unescape(r"a\nb\tc\\d\'e\"f") == "a\nb\tc\\d'e\"f"
    assert i18n.unescape(r"x\qy") == "xqy"


def test_has_text_needs_a_letter(i18n):
    assert i18n.has_text("Open")
    assert i18n.has_text("1 file")
    assert not i18n.has_text("123 -- ...")
    assert not i18n.has_text("")


def test_placeholders_are_sorted_and_only_word_braces(i18n):
    assert i18n.placeholders("{b} of {a} {b} and {not a name}") == ["{a}", "{b}", "{b}"]
    assert i18n.placeholders("none here") == []


def test_extract_keys_finds_single_and_double_quoted_calls(i18n):
    source(i18n, "app.ts", "const a = t('Open file');\nconst b = t(\"Save file\", {n: 1});\n")
    assert i18n.extract_keys() == ["Open file", "Save file"]


def test_extract_keys_unescapes_and_deduplicates(i18n):
    source(i18n, "a.ts", "t('It\\'s here'); t('It\\'s here');\n")
    source(i18n, "b.ts", "t('It\\'s here')\n")
    assert i18n.extract_keys() == ["It's here"]


def test_extract_keys_reads_both_forms_of_a_plural_call(i18n):
    source(i18n, "a.ts", "tn(count, '{n} vertex', '{n} vertices');\ntn(items.length, \"One\", \"Many\", {x: 1});\n")
    assert i18n.extract_keys() == ["Many", "One", "{n} vertex", "{n} vertices"]


def test_extract_keys_sorts_without_regard_to_case(i18n):
    source(i18n, "a.ts", "t('banana'); t('Apple'); t('cherry');\n")
    assert i18n.extract_keys() == ["Apple", "banana", "cherry"]


def test_extract_keys_ignores_text_without_letters_and_empty_strings(i18n):
    source(i18n, "a.ts", "t('123'); t(''); t('...'); t('ok');\n")
    assert i18n.extract_keys() == ["ok"]


def test_extract_keys_ignores_lookalike_function_names(i18n):
    source(i18n, "a.ts", "const x = split('abc'); const y = get('def'); obj.t('ghi'); t('real');\n")
    assert "abc" not in i18n.extract_keys()
    assert "def" not in i18n.extract_keys()
    assert "real" in i18n.extract_keys()


def test_extract_keys_skips_the_tables_and_the_dock_folder(i18n):
    source(i18n, "ui/i18n/es.ts", "t('from a table');\n")
    source(i18n, "dock/panel.ts", "t('from the dock');\n")
    source(i18n, "ui/panel.ts", "t('from the panel');\n")
    assert i18n.extract_keys() == ["from the panel"]


def test_extract_keys_searches_nested_folders_only_for_ts_files(i18n):
    source(i18n, "a/b/c/deep.ts", "t('deep key');\n")
    source(i18n, "a/readme.md", "t('in markdown');\n")
    assert i18n.extract_keys() == ["deep key"]


def test_extract_keys_finds_calls_split_over_a_line_break(i18n):
    source(i18n, "a.ts", "t(\n  'wrapped'\n);\n")
    assert i18n.extract_keys() == ["wrapped"]


def test_load_table_reads_entries_and_unescapes(i18n):
    path = i18n.TABLES / "es.ts"
    path.write_text('export const es = {\n  "Open": "Abrir",\n  "Say \\"hi\\"": "Di \\"hola\\"",\n  // comment\n  "Last": "Ultimo"\n};\n', encoding="utf-8")
    assert i18n.load_table(path) == {"Open": "Abrir", 'Say "hi"': 'Di "hola"', "Last": "Ultimo"}


def test_load_table_returns_nothing_for_a_file_without_entries(i18n):
    path = i18n.TABLES / "xx.ts"
    path.write_text("export const xx = {};\n", encoding="utf-8")
    assert i18n.load_table(path) == {}


@pytest.mark.parametrize(
    "key,expected",
    [
        ("Open", True),
        ("Missing", False),
        ("Open...", True),
        ("Open:", True),
        ("Nothing...", False),
        ("Nothing:", False),
        ("Open::", False),
    ],
)
def test_known_looks_up_keys_without_their_trailing_marks(i18n, key, expected):
    assert i18n.known({"Open": "Abrir"}, key) is expected


def test_known_accepts_a_key_stored_with_its_own_trailing_mark(i18n):
    assert i18n.known({"Open...": "Abrir..."}, "Open...") is True
    assert i18n.known({"Name:": "Nombre:"}, "Name:") is True


def test_known_does_not_treat_a_stored_base_as_covering_a_double_colon(i18n):
    assert i18n.known({"Open:": "x"}, "Open::") is False


def test_check_passes_when_every_key_is_translated(i18n, capsys):
    source(i18n, "a.ts", "t('Open'); t('Close...');\n")
    table(i18n, "es", {"Open": "Abrir", "Close": "Cerrar"})
    assert i18n.check() == 0
    assert "2/2" in capsys.readouterr().out


def test_check_fails_and_lists_missing_keys(i18n, capsys):
    source(i18n, "a.ts", "t('Open'); t('Close'); t('Save');\n")
    table(i18n, "es", {"Open": "Abrir"})
    assert i18n.check() == 1
    out = capsys.readouterr().out
    assert "1/3" in out
    assert "missing 'Close'" in out
    assert "missing 'Save'" in out


def test_check_lists_at_most_five_missing_keys_per_table(i18n, capsys):
    source(i18n, "a.ts", "".join(f"t('Key {c}'); " for c in "abcdefgh"))
    table(i18n, "es", {"Other": "Otro"})
    assert i18n.check() == 1
    out = capsys.readouterr().out
    assert out.count("missing ") == 5
    assert "0/8" in out


def test_check_flags_a_placeholder_mismatch(i18n, capsys):
    source(i18n, "a.ts", "t('Moved {n} items');\n")
    table(i18n, "es", {"Moved {n} items": "Movidos {m} elementos"})
    assert i18n.check() == 1
    assert "placeholders differ" in capsys.readouterr().out


def test_check_treats_a_reordered_placeholder_list_as_equal(i18n, capsys):
    source(i18n, "a.ts", "t('{a} then {b}');\n")
    table(i18n, "es", {"{a} then {b}": "{b} luego {a}"})
    assert i18n.check() == 0


def test_check_flags_a_dropped_placeholder(i18n, capsys):
    source(i18n, "a.ts", "t('Value {n}');\n")
    table(i18n, "fr", {"Value {n}": "Valeur"})
    assert i18n.check() == 1


def test_check_flags_a_table_with_no_entries(i18n, capsys):
    source(i18n, "a.ts", "t('Open');\n")
    (i18n.TABLES / "de.ts").write_text("export const de = {};\n", encoding="utf-8")
    assert i18n.check() == 1
    assert "de: no entries found" in capsys.readouterr().out


def test_check_ignores_the_language_list_file(i18n, capsys):
    source(i18n, "a.ts", "t('Open');\n")
    (i18n.TABLES / "langs.ts").write_text("export const langs = ['es'];\n", encoding="utf-8")
    table(i18n, "es", {"Open": "Abrir"})
    assert i18n.check() == 0
    assert "langs" not in capsys.readouterr().out


def test_regional_tables_are_only_checked_for_placeholders(i18n, capsys):
    source(i18n, "a.ts", "t('Open'); t('Close');\n")
    table(i18n, "es", {"Open": "Abrir", "Close": "Cerrar"})
    table(i18n, "es-MX", {"Open": "Abrir ya"})
    assert i18n.check() == 0
    out = capsys.readouterr().out
    assert "regional overrides (1)" in out


def test_a_regional_table_with_a_bad_placeholder_still_fails(i18n, capsys):
    source(i18n, "a.ts", "t('Open');\n")
    table(i18n, "es", {"Open": "Abrir"})
    table(i18n, "fr-CA", {"Hello {name}": "Allo"})
    assert i18n.check() == 1


def test_check_with_no_tables_passes(i18n):
    source(i18n, "a.ts", "t('Open');\n")
    assert i18n.check() == 0


def test_extract_prints_keys_and_counts_on_stderr(i18n, capsys):
    source(i18n, "a.ts", "t('Open'); t('Close');\n")
    assert i18n.extract() == 0
    captured = capsys.readouterr()
    assert captured.out.splitlines() == ["Close", "Open"]
    assert "2 interface strings" in captured.err


def test_the_real_tables_have_balanced_placeholders_against_the_real_sources():
    module = load("rb04_i18n_real", "setup/i18n.py")
    for path in sorted(module.TABLES.glob("*.ts")):
        if path.stem in module.NOT_TABLES:
            continue
        for en, tr in module.load_table(path).items():
            assert module.placeholders(en) == module.placeholders(tr), f"{path.stem}: {en!r}"
    assert module.ROOT == REPO
