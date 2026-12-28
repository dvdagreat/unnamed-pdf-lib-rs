"""Checks that text in several scripts can be copied in four PDF readers.

Reads the PDF of the example `languages` and looks for every word of its text.
Needs pypdfium2, pymupdf, poppler-utils and the npm package pdfjs-dist.
"""

import re
import subprocess
import sys
import unicodedata
from pathlib import Path

import pymupdf
import pypdfium2

SOURCE = Path("crates/facade/examples/languages.rs")
PDF = "target/examples-output/languages.pdf"
READ_WITH_PDFJS = """
import {readFileSync} from 'node:fs';
import {getDocument} from 'pdfjs-dist/legacy/build/pdf.mjs';
const data = new Uint8Array(readFileSync(process.argv[1]));
const page = await (await getDocument({data, verbosity: 0}).promise).getPage(1);
const {items} = await page.getTextContent();
console.log(items.map(({str, hasEOL}) => str + (hasEOL ? '\\n' : '')).join(''));
"""


def run(*command: str) -> str:
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    return result.stdout


def visible(text: str) -> str:
    """Leaves out characters that only control how others look."""
    return "".join(c for c in text if unicodedata.category(c) != "Cf")


def words_of_the_example() -> list[str]:
    block = SOURCE.read_text().split("let samples = [")[1].split("];")[0]
    texts = re.findall(r'"(.*)"', block)
    return [word for text in texts for word in re.split(r"[\s:.,،।。、]+", text) if word]


def main() -> int:
    readers = {
        "Poppler": run("pdftotext", "-raw", PDF, "-"),
        "PDFium, used by Chrome": pypdfium2.PdfDocument(PDF)[0]
        .get_textpage()
        .get_text_range(),
        "MuPDF": pymupdf.open(PDF)[0].get_text(),
        "pdf.js, used by Firefox": run(
            "node", "--input-type=module", "-e", READ_WITH_PDFJS, PDF
        ),
    }
    words = words_of_the_example()
    failed = False
    for name, text in readers.items():
        copied = unicodedata.normalize("NFC", visible(text))
        # A long word can continue on the next line.
        copied = copied.replace("\r", "") + copied.replace("\r", "").replace("\n", "")
        missing = [word for word in words if unicodedata.normalize("NFC", word) not in copied]
        print(f"{name}: {len(words) - len(missing)} of {len(words)} words")
        for word in missing:
            print(f"  missing: {word}")
        failed |= bool(missing)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
