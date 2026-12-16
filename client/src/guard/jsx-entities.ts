// The text of a JSX element and the string of a JSX attribute are written with HTML entities (`&nbsp;`, `&#183;`, `&#xB7;`)
// and mean the characters they stand for: the owner reads those, so the guard of words and the guard of text fields read
// them too. JSX knows the 253 names that XHTML 1.0 has, the 252 of HTML 4.01 (https://www.w3.org/TR/html401/sgml/entities.html)
// and `apos`; any other name stays as it is written.

/// The 96 names of the Latin-1 entities, from U+00A0 up one at a time.
const LATIN_1 =
  'nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para ' +
  'middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave ' +
  'Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc ' +
  'Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc ' +
  'iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml';

/// The 157 names of the other entities, each with its code point.
const OTHERS =
  'quot 34 amp 38 apos 39 lt 60 gt 62 OElig 338 oelig 339 Scaron 352 scaron 353 Yuml 376 fnof 402 circ 710 tilde 732 ' +
  'Alpha 913 Beta 914 Gamma 915 Delta 916 Epsilon 917 Zeta 918 Eta 919 Theta 920 Iota 921 Kappa 922 Lambda 923 Mu 924 ' +
  'Nu 925 Xi 926 Omicron 927 Pi 928 Rho 929 Sigma 931 Tau 932 Upsilon 933 Phi 934 Chi 935 Psi 936 Omega 937 ' +
  'alpha 945 beta 946 gamma 947 delta 948 epsilon 949 zeta 950 eta 951 theta 952 iota 953 kappa 954 lambda 955 mu 956 ' +
  'nu 957 xi 958 omicron 959 pi 960 rho 961 sigmaf 962 sigma 963 tau 964 upsilon 965 phi 966 chi 967 psi 968 omega 969 ' +
  'thetasym 977 upsih 978 piv 982 ' +
  'ensp 8194 emsp 8195 thinsp 8201 zwnj 8204 zwj 8205 lrm 8206 rlm 8207 ndash 8211 mdash 8212 lsquo 8216 rsquo 8217 ' +
  'sbquo 8218 ldquo 8220 rdquo 8221 bdquo 8222 dagger 8224 Dagger 8225 bull 8226 hellip 8230 permil 8240 prime 8242 ' +
  'Prime 8243 lsaquo 8249 rsaquo 8250 oline 8254 frasl 8260 euro 8364 image 8465 weierp 8472 real 8476 trade 8482 ' +
  'alefsym 8501 larr 8592 uarr 8593 rarr 8594 darr 8595 harr 8596 crarr 8629 lArr 8656 uArr 8657 rArr 8658 dArr 8659 ' +
  'hArr 8660 forall 8704 part 8706 exist 8707 empty 8709 nabla 8711 isin 8712 notin 8713 ni 8715 prod 8719 sum 8721 ' +
  'minus 8722 lowast 8727 radic 8730 prop 8733 infin 8734 ang 8736 and 8743 or 8744 cap 8745 cup 8746 int 8747 ' +
  'there4 8756 sim 8764 cong 8773 asymp 8776 ne 8800 equiv 8801 le 8804 ge 8805 sub 8834 sup 8835 nsub 8836 sube 8838 ' +
  'supe 8839 oplus 8853 otimes 8855 perp 8869 sdot 8901 lceil 8968 rceil 8969 lfloor 8970 rfloor 8971 lang 9001 ' +
  'rang 9002 loz 9674 spades 9824 clubs 9827 hearts 9829 diams 9830';

function table(): Map<string, number> {
  const names = new Map<string, number>();
  LATIN_1.split(' ').forEach((name, i) => names.set(name, 0xa0 + i));
  const others = OTHERS.split(' ');
  for (let i = 0; i < others.length; i += 2) names.set(others[i], Number(others[i + 1]));
  return names;
}

export const ENTITIES: ReadonlyMap<string, number> = table();

const REFERENCE = /&(?:#(\d+)|#x([\da-fA-F]+)|([0-9a-zA-Z]+));/g;

/// The text with each entity it names replaced by its character, as JSX reads it. A number past U+10FFFF and a name that
/// is not one of JSX's stay as written.
export function decodeJsxText(text: string): string {
  return text.replace(REFERENCE, (written: string, decimal?: string, hex?: string, name?: string): string => {
    const code = decimal !== undefined ? Number(decimal) : hex !== undefined ? parseInt(hex, 16) : ENTITIES.get(name as string);
    return code === undefined || code > 0x10ffff ? written : String.fromCodePoint(code);
  });
}
