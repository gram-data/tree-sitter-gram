const SYMBOL = /[a-zA-Z_][0-9a-zA-Z_.\-@]*/;

// A `//` or `/** */` comment on the opening line of a fence. The prefix is any
// whitespace but a newline, since extras would otherwise skip it.
const FENCE_LINE_COMMENT =
  /[^\S\n]*(\/\/[^\n]*|\/\*\*([^*\/][^*]*\*+|\*+)([^\/*][^*]*\*+)*\/)/;

module.exports = grammar({
  name: "gram",

  extras: ($) => [
    /\s/,
    $.comment,
    $.doc_comment,
  ],

  rules: {
    gram_pattern: ($) => seq(field("root", optional($.record)), repeat($._top_level_pattern)),

    _top_level_pattern: ($) => choice($.annotated_pattern, $.subject_pattern,$.node_pattern, $.relationship_pattern),

    annotated_pattern: ($) =>
      seq(
        field("annotations", $.annotations),
        field("elements", choice($.subject_pattern, $._path_pattern)),
      ),

    subject_pattern: ($) =>
      seq(
        "[",
        field("subject", optional($._subject)),
        field("elements", optional(seq("|", $.subject_pattern_elements))),
        "]",
      ),

    subject_pattern_elements: ($) => commaSep1($._subject_pattern_element),

    _subject_pattern_element: ($) => choice($.subject_pattern, $._path_pattern, $.pattern_reference),

    annotations: ($) =>
      choice(
        seq($.identified_annotation, repeat($.property_annotation)),
        repeat1($.property_annotation),
      ),

    property_annotation: ($) =>
      seq("@", field("key", $.symbol), "(", field("value", $._value), ")"),

    identified_annotation: ($) =>
      seq(
        "@@",
        choice(
          field("identifier", $._identifier),
          field("labels", $.labels),
          seq(
            field("identifier", $._identifier),
            field("labels", $.labels),
          ),
        ),
      ),

    _path_pattern: ($) => choice($.relationship_pattern, $.node_pattern),

    node_pattern: ($) =>
      seq(
        "(",
        field("subject", optional($._subject)),
        ")",
      ),

    relationship_pattern: ($) =>
      seq(
        field("left", $.node_pattern),
        field("kind", $._relationship_kind),
        field("right", $._path_pattern),
      ),

    pattern_reference: ($) => field("identifier", $._identifier),

    _identifier: ($) => choice($.symbol, $.quoted_name, $.integer),

    _subject: ($) =>
      choice(
        choice(
          field("identifier", $._identifier),
          field("labels", $.labels),
          field("record", $.record),
        ),
        seq(field("identifier", $._identifier), field("labels", $.labels)),
        seq(field("identifier", $._identifier), field("record", $.record)),
        seq(field("labels", $.labels), field("record", $.record)),
        seq(
          field("identifier", $._identifier),
          field("labels", $.labels),
          field("record", $.record),
        ),
      ),

    _value: ($) =>
      choice(
        prec.right(2, $.range),
        prec.right(1, $._numeric_literal),
        prec(3, $.boolean_literal),
        prec(2, $.tagged_string),
        prec(1, $.symbol),
        $.string_literal,
        $.array,
        $.map,
      ),

    _scalar_value: ($) =>
      choice(
        prec.right(2, $.range),
        prec.right(1, $._numeric_literal),
        prec(3, $.boolean_literal),
        prec(2, $.tagged_string),
        prec(1, $.symbol),
        $.string_literal,
      ),

    array: ($) => seq("[", commaSepTrailing($._scalar_value), "]"),

    labels: ($) => repeat1($._label),

    _label: ($) => seq(choice(":", "::"), choice($.symbol, $.quoted_name)),

    record: ($) => seq("{", commaSepTrailing($.record_property), "}"),

    record_property: ($) =>
      seq(
        field("key", $._key_name),
        choice(":", "::"),
        field("value", $._value),
      ),

    map: ($) => seq("{", commaSepTrailing($.map_entry), "}"),

    map_entry: ($) =>
      seq(
        field("key", $._key_name),
        ":",
        field("value", choice($._scalar_value, $.array)),
      ),

    symbol: ($) => token(SYMBOL),

    range: ($) =>
      choice(
        seq(
          field("lower", $._numeric_literal),
          "..",
          field("upper", $._numeric_literal),
        ),
        seq(field("lower", $._numeric_literal), "..."),
        seq("...", field("upper", $._numeric_literal)),
      ),

    boolean_literal: ($) => choice("true", "false"),

    _numeric_literal: ($) =>
      choice($.integer, $.decimal, $.hexadecimal, $.octal, $.measurement),

    integer: ($) => {
      const integer = /-?(0|[1-9]\d*)/;
      return token(integer);
    },

    decimal: ($) => {
      const decimal = /-?(0|[1-9]\d*)\.\d+/;
      return token(decimal);
    },

    hexadecimal: ($) => {
      const hexadecimal = /0x[0-9a-fA-F]+/;
      return token(hexadecimal);
    },

    octal: ($) => {
      const octal = /0[0-7]+/;
      return token(octal);
    },

    measurement: ($) => {
      // Integer or decimal magnitude followed by a letter suffix,
      // e.g. 168cm, -5m, 3.5kg.
      const measurement = /-?(0|[1-9]\d*)(\.\d+)?([a-zA-Z]+)/;
      return token(measurement);
    },

    quoted_name: ($) =>
      delimit_string(alias($._backticked_text, $.string_content), "`"),

    double_quoted_name: ($) =>
      delimit_string(alias($._double_quoted_text, $.string_content), '"'),

    _key_name: ($) =>
      choice($.symbol, $.quoted_name, $.double_quoted_name),

    string_literal: ($) =>
      choice(
        $._single_quoted_string,
        $._double_quoted_string,
        $._backticked_string,
        $._fenced_string,
      ),

    _single_quoted_string: ($) =>
      delimit_string(alias($._single_quoted_text, $.string_content), "'"),

    _single_quoted_text: ($) => token.immediate(prec(1, /(\\['bfnrt/\\]|[^'\\\n])*/)),

    _double_quoted_string: ($) =>
      delimit_string(alias($._double_quoted_text, $.string_content), '"'),

    _double_quoted_text: ($) => token.immediate(prec(1, /(\\["bfnrt/\\]|[^"\\\n])*/)),

    _backticked_string: ($) =>
      delimit_string(alias($._backticked_text, $.string_content), "`"),

    _backticked_text: ($) => token.immediate(prec(1, /(\\[`bfnrt/\\]|[^`\\\n])*/)),

    _fenced_string: ($) => seq("```", $._fenced_string_body),

    _fenced_string_body: ($) =>
      seq(
        choice(/\r?\n/, never(FENCE_LINE_COMMENT)),
        field(
          "content",
          optional(alias($._fenced_string_content, $.string_content)),
        ),
        "```",
      ),

    _fenced_string_content: ($) => token.immediate(prec(1, /([^`]|`[^`]|``[^`])+/)),

    tagged_string: ($) =>
      choice(
        seq(
          field("tag", $.symbol),
          choice(
            token.immediate("`"),
            // A block comment ending against the backtick would otherwise pass
            // as an extra. The backtick is part of the match so that comments
            // after a plain symbol value are unaffected.
            never(/\s*\/\*\*([^*\/][^*]*\*+|\*+)([^\/*][^*]*\*+)*\/`/),
          ),
          field("content", alias($._backticked_text, $.string_content)),
          "`",
        ),
        seq(
          "```",
          field("tag", alias(token.immediate(SYMBOL), $.symbol)),
          choice(token.immediate(/[ \t]*\r?\n/), never(FENCE_LINE_COMMENT)),
          field(
            "content",
            optional(alias($._fenced_string_content, $.string_content)),
          ),
          "```",
        ),
      ),

    _relationship_kind: ($) =>
      choice(
        $.undirected_arrow,
        $.left_arrow,
        $.right_arrow,
        $.bidirectional_arrow,
      ),

    undirected_arrow: ($) =>
      choice(
        seq(
          "-",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "-",
        ),
        seq(
          "=",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "=",
        ),
        seq(
          "~",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "~",
        ),
      ),

    right_arrow: ($) =>
      choice(
        seq(
          "-",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "->",
        ),
        seq(
          "=",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "=>",
        ),
        seq(
          "~",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "~>",
        ),
      ),

    left_arrow: ($) =>
      choice(
        seq(
          "<-",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "-",
        ),
        seq(
          "<=",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "=",
        ),
        seq(
          "<~",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "~",
        ),
      ),

    bidirectional_arrow: ($) =>
      choice(
        seq(
          "<-",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "->",
        ),
        seq(
          "<=",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "=>",
        ),
        seq(
          "<~",
          optional(
            seq(
              "[",
              field("subject", optional($._subject)),
              "]",
            ),
          ),
          "~>",
        ),
      ),

    comment: ($) => token(seq("//", /.*/)),

    // Documentation comment: `/** ... */`. Content is injected as `gramdoc`
    // (see queries/injections.scm). `/**/` is not a doc comment.
    doc_comment: ($) => token(seq("/**", /([^*\/][^*]*\*+|\*+)([^\/*][^*]*\*+)*/, "/")),
  },
});

/**
 * Rejects a comment where none may appear. Extras cannot be switched off for
 * part of a rule, so this lexes the comment as a token of its own, followed by
 * a token that can never match.
 *
 * @param {RegExp} comment
 */
function never(comment) {
  return seq(token.immediate(prec(3, comment)), token.immediate(/[^\u0000-\u{10FFFF}]/u));
}

function delimit_string(rule, delimiter) {
  return seq(delimiter, field("content", rule), delimiter);
}
/**
 * Creates a rule to match one or more of the rules separated by a comma
 *
 * @param {RuleOrLiteral} rule
 *
 * @return {SeqRule}
 *
 */
function commaSep1(rule) {
  return seq(rule, repeat(seq(",", rule)));
}

/**
 * Creates a rule to optionally match one or more of the rules separated by a comma
 *
 * @param {RuleOrLiteral} rule
 *
 * @return {ChoiceRule}
 *
 */
function commaSep(rule) {
  return optional(commaSep1(rule));
}

/**
 * Creates a rule to match one or more of the rules separated by a colon
 *
 * @param {RuleOrLiteral} rule
 *
 * @return {SeqRule}
 *
 */
function colonSep1(rule) {
  return seq(rule, repeat(seq(":", rule)));
}

/**
 * Creates a rule to match one or more of the rules separated by another rule
 *
 * @param {RuleOrLiteral} rule
 *
 * @return {SeqRule}
 *
 */
function ruleSep1(rule, separator) {
  return seq(rule, repeat(seq(separator, rule)));
}

/**
 * Like commaSep, but accepts one optional trailing comma after the last item.
 * An empty list, a lone comma, and doubled commas remain invalid.
 *
 * @param {RuleOrLiteral} rule
 *
 * @return {ChoiceRule}
 *
 */
function commaSepTrailing(rule) {
  return optional(seq(commaSep1(rule), optional(",")));
}
