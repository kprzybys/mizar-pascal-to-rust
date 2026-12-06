#!/usr/bin/env python3
"""Writes the scanner characterization inputs: fixture.dct (the reserved
words and punctuation of a real article's dictionary plus symbols chosen to
exercise the longest-match search) and cases/*.miz. A case whose name ends
in _l is scanned with -l (long lines allowed).

Regenerate the expected output after changing this file: see check.sh."""
import os

DIR = os.path.dirname(os.path.abspath(__file__))

# The non-vocabulary lines of the accommodated xboole_0.dct, verbatim:
# punctuation, reserved words (with their real one-byte kinds, which the
# parser relies on, e.g. for begin) and the placeholders $1..$10.
RESERVED = [
    b'\xaf0 #)', b'Z1 $1', b'Z2 $2', b'Z3 $3', b'Z4 $4', b'Z5 $5', b'Z6 $6',
    b'Z7 $7', b'Z8 $8', b'Z9 $9', b'Z10 $10', b'&0 &', b'(3 (', b'\xae0 (#',
    b')3 )', b',0 ,', b'\xd30 ->', b'.0 ...', b'\xc10 .=', b':0 :', b';0 ;',
    b'=1 =', b'[1 [', b']1 ]', b'a0 according', b'\xfd0 aggregate',
    b'\xeb0 all', b'\xfe0 and', b'\xc50 antonym', b'\x910 are', b'\xd40 as',
    b'\xca0 assume', b'\xac0 attr', b'x0 axiom', b'\xd60 be', b'\xb20 begin',
    b'\xa10 being', b"'0 by", b'\xa40 canceled', b'\xe70 case',
    b'\xe20 cases', b'\xab0 cluster', b'\xce0 consider', b'%0 contradiction',
    b'\x870 correctness', b'\xfa0 deffunc', b'\x9f0 define', b'+0 definition',
    b'\xf90 defpred', b'\xa50 do', b'\xa60 does', b'>0 end', b'\xb00 environ',
    b'e0 equals', b'\x9c0 ex', b'\xee0 exactly', b'\x9d0 for', b'"0 from',
    b'\xf10 func', b'\xcc0 given', b'\xb90 hence', b'\xbc0 hereby',
    b'\xf50 holds', b'#0 identify', b'\x8c0 if', b'\xf00 iff',
    b'\xf30 implies', b'\x900 is', b'\xea0 it', b'\xc80 let', b'\xf70 means',
    b'\xef0 mode', b'\xa90 non', b'\xaa0 not', b'-0 notation', b'<0 now',
    b'\xf80 of', b'\xa70 or', b'\x930 otherwise', b'\xa20 over', b'\xe30 per',
    b'\xf20 pred', b'\xe80 prefix', b'/0 proof', b'\xf60 provided',
    b'\xd50 qua', b'\xe60 reconsider', b'\xe50 redefine', b'c0 reduce',
    b'*0 registration', b'\xd70 reserve', b'\xe40 scheme', b's0 section',
    b'\xe10 selector', b'\xe01 set', b'\xf40 st', b'\xed0 struct',
    b'\xfb0 such', b'\xcd0 suppose', b'\xc40 synonym', b'\xc90 take',
    b'\xfc0 that', b'\xe90 the', b'\xc00 then', b'\xec0 theorem',
    b'$0 thesis', b'\xcb0 thus', b't0 to', b'r0 wrt', b'\xa80 where',
    b'w0 when', b'h0 with', b'{2 {', b'}2 }',
]

# Kind, number, spelling: symbols for the longest-match search.
SYMBOLS = [
    ('O', 1, '+'), ('O', 2, '++'), ('O', 3, '+-+'), ('O', 4, '\\/'),
    ('O', 5, '/\\'), ('R', 1, '<='), ('R', 2, '<'), ('R', 3, '<=>'),
    ('O', 6, '..'), ('M', 1, 'Element'), ('V', 1, 'empty'),
    ('V', 2, 'non-empty'), ('O', 7, 'a+'), ('X', 1, 'Ab'), ('O', 8, '2a'),
    ('O', 9, '_'), ('O', 10, '*'), ('O', 11, '**'), ('O', 12, '***'),
    ('K', 1, '[:'), ('L', 1, ':]'), ('O', 13, '|.'), ('O', 14, '.|'),
    ('R', 4, 'c='), ('O', 15, '-'), ('O', 16, '"'), ('O', 17, "'"),
]


def write_dct():
    with open(os.path.join(DIR, 'fixture.dct'), 'wb') as f:
        for line in RESERVED:
            f.write(line + b'\n')
        for kind, nr, s in SYMBOLS:
            f.write(f'{kind}{nr} {s}\n'.encode('latin-1'))


HEAD = b'environ\n vocabularies TEST;\nbegin\n'

CASES = {
    'basic': HEAD + b'reserve x,y for set;\ntheorem T1: x = y implies y = x;\n',
    'numerals': (b'environ\n'
                 b'0 1 9 10 007 0x 12a 1_000 2147483647 2147483648\n'
                 b'4294967296 99999999999 00000000001 1.5 2a 2ab 12a+\n'
                 b'begin\n'
                 b'0 1 007 1_000 2147483647 2147483648 0000000000 02147483647\n'
                 b'x1 1x a1_b _1 1.2.3 3:4 5,6\n'),
    'underscore': (b'environ\n a_b _a a_ __ _ a__b a_1\n'
                   b'begin\n a_b _a a_ __ _ a__b a_1 x_ _x\n'),
    'symbols': (HEAD +
                b'+ ++ +++ ++++ +-+ +- +-+- -+ \\/ /\\ \\/\\ /\\/\n'
                b'< <= <=> <=< <=>= <> =< ==\n'
                b'. .. ... .... ..... .= ..= .|. |. .| |\n'
                b'Element Elements Elem element Element+ Element_x\n'
                b'empty emptyx non-empty non-emptyx non- non empty\n'
                b'a+ a+b a ab Ab Abc A Ab+ a+a+\n'
                b'* ** *** **** ***** x*y x**y\n'
                b'[: :] [:x,y:] [:[:a:]:] (# #) (#x#)\n'
                b'c= c=x c c== xc=y\n'
                b'"a" \'b\' a\' a"\n'
                b'x+y+z (x)(y) x;y;z {x}[y](z)\n'),
    'comments': (HEAD +
                 b':: a whole line comment\n'
                 b'x = y; :: trailing comment\n'
                 b'x:: no space\n'
                 b'  :: indented comment\n'
                 b'::$N pragma one\n'
                 b'::$C   pragma with trailing spaces   \n'
                 b'::$\n'
                 b'x ::$N not at column one\n'
                 b' ::$N indented pragma\n'
                 b'a :::: b\n'
                 b': :: x\n'
                 b'y;\n'),
    'pragma_eof': (HEAD + b'x = y;\n::$EOF\nz = w;\nnot read;\n'),
    'pragma_eof2': (HEAD + b'x = y;\n::$EOF and more text\nz;\n'),
    'bad_chars': (HEAD +
                  b'x\ty\n'
                  b'a = b;\r\n'
                  b'c = d;\r\n'
                  b'\xe9t\xe9 caf\xe9\n'
                  b'x\x01y \x7f z\n'
                  b'~ ` @ ? ! %\n'
                  b'x~y a@b\n'
                  b'\x1e \x1f end\n'
                  b'\tindent\n'
                  b'trailing tab\t\n'
                  b'x\xff\n'),
    'long_lines': (HEAD +
                   b'x' * 79 + b'\n' +
                   b'y' * 80 + b'\n' +
                   b'z' * 81 + b'\n' +
                   b'a = b; ' * 15 + b'\n' +
                   b'q' * 78 + b' r\n' +
                   b'q' * 79 + b' r\n' +
                   b'w' * 300 + b'\n' +
                   (b'n' * 70 + b' :: comment pushes past eighty columns\n') +
                   b'last;\n'),
    'empty': b'',
    'spaces_only': b'   \n\n  \n',
    'no_newline': HEAD + b'x = y',
    'blank_lines': HEAD + b'\n\n\n   \nx\n\n\n',
    'idents': (HEAD + b'x y x z y x abc ABC Abc aBc x y\n'
               b'reserve x for set;\nfor y, x being set holds x = y;\n'
               b'a12345678901234567890 alpha beta gamma alpha\n'),
    'spellings': (HEAD + b'$1 $2 $10 $11 $0 $ $$1 x$1\n'),
}
CASES['long_lines_l'] = CASES['long_lines']
CASES['bad_chars_l'] = CASES['bad_chars']


def main():
    write_dct()
    os.makedirs(os.path.join(DIR, 'cases'), exist_ok=True)
    for name, text in CASES.items():
        with open(os.path.join(DIR, 'cases', name + '.miz'), 'wb') as f:
            f.write(text)


if __name__ == '__main__':
    main()
