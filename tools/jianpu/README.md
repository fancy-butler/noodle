# Jianpu reader: training and testing

Noodle reads jianpu (numbered notation) off photos, scans and PDFs (`src/jp_read.rs`). The
only learned part is a small symbol classifier (`weights.bin`, ~85 KB), trained entirely on
pages these scripts make up. No one's scores are used.

    python3 glyphs.py /tmp/jpg 120          # sheets of single glyphs (digits, ♯ ♭, letters, hanzi)
    python3 gen.py /tmp/jpb 80              # whole made-up pages, with where each glyph went (.box)
    noodle --jp-feats /tmp/jpg  > feats.tsv  # Noodle's own blob cutter labels the pieces
    noodle --jp-feats /tmp/jpb >> feats.tsv
    python3 train.py feats.tsv weights.bin

Testing (token error rate against the generator's truth):

    python3 gen.py /tmp/jpt 20 --test       # fonts kept out of training (fonts_test.txt)
    python3 photo.py /tmp/jpt /tmp/jpp      # the same pages as phone photos
    python3 score.py /tmp/jpt [-v]

`fonts_train.txt` / `fonts_test.txt` list font files on the machine that made them; edit them
for yours (lining figures only — old-style digits don't occur in jianpu books).

At 0.94.0: 1.4% token errors on clean pages in unseen fonts, 3.6% on simulated phone photos.
