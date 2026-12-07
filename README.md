# mjw

> Dedicated to María Josefa Wonenburger Planells (1927–2014), a mathematician from A Coruña. She is known for her work on group theory and orthogonal groups, including the decomposition of a linear transformation into a product of two involutions. <https://en.wikipedia.org/wiki/Maria_Wonenburger>

Implementation of [MathML Core](https://w3c.github.io/mathml-core/) layout.

Made to be primarily used by [Servo](https://github.com/servo/servo), possibly extendable to other engines.

<img height="800" alt="Comparison of TeX and MathML Core on Servo" src="https://github.com/user-attachments/assets/e0bf7bde-5a85-47e7-9e5a-2a5e66919857" />

This crate has no DOM and no CSS engine of its own. A host gives it a computed style, a font, and the children of the element being laid out, and gets back a box with the size, the position of each child, the rules to paint and the glyphs to paint.

It covers `mrow` and the other grouping elements, the operator dictionary and operator spacing, `mfrac`, `msub`, `msup`, `msubsup`, `msqrt`, `mroot`, `munder`, `mover`, `munderover`, `mmultiscripts`, `mspace`, `mpadded`, and stretching from the OpenType MATH table.

`mtable` and the other table elements, `mstyle`, `mphantom` and the annotation elements are the host's job, because they are ordinary CSS boxes with a user agent stylesheet.

The operator dictionary is generated from the WPT table and the MathML Core table, which is the only source for `fence` and `separator`.
