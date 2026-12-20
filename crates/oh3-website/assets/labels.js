// The text of a busy block (ADR 0026): the studios it names and "booked". One classic script, inlined into the page
// before calendar.js: it defines the global OH3Labels with a pure function (tested with node, js-tests/).
var OH3Labels = (function () {
  "use strict";

  var TEXTS = {
    de: { booked: "belegt", allBooked: "Alle Studios belegt" },
    en: { booked: "booked", allBooked: "All studios booked" },
  };

  // "Studio 1 und Studio 2 belegt": the names of the part's studios in the language's list format; "Alle Studios
  // belegt" when it names every one of several studios. `names` are the file's studios, `indices` the part's.
  // The names stay text: nothing here escapes or interprets them.
  function bookedText(lang, names, indices) {
    var t = lang === "de" ? TEXTS.de : TEXTS.en;
    if (names.length > 1 && indices.length === names.length) {
      return t.allBooked;
    }
    var chosen = indices.map(function (index) {
      return names[index];
    });
    return joinNames(lang, chosen) + " " + t.booked;
  }

  // The language's list format; by hand ("A, B und C") in browsers without Intl.ListFormat (Safari before 14.1).
  function joinNames(lang, names) {
    if (typeof Intl.ListFormat === "function") {
      return new Intl.ListFormat(lang, { type: "conjunction" }).format(names);
    }
    var and = lang === "de" ? " und " : " and ";
    if (names.length < 2) {
      return names.join("");
    }
    return names.slice(0, -1).join(", ") + and + names[names.length - 1];
  }

  return { bookedText: bookedText };
})();
