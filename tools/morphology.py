# Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
"""One-time OpenCorpora export for the compact Q9 dictionary."""
import itertools
from pathlib import Path
import re
from pymorphy3 import MorphAnalyzer

morph = MorphAnalyzer()
with Path("data/morph.txt").open("w",encoding="utf-8") as out:
    for word,_ in itertools.groupby(morph.dictionary.words.iterkeys()):
        if re.fullmatch("[а-яё]{3,24}",word):
            print(word,file=out)
            if "ё" in word:
                print(word.replace("ё","е"),file=out)
