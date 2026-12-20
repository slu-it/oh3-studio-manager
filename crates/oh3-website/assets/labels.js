// The text of a busy block (ADR 0026): the studio's name and "booked". One classic script, inlined into the page
// before layout.js and calendar.js: it defines the global OH3Labels with a pure function (tested with node,
// js-tests/).
var OH3Labels = (function () {
  "use strict";

  var TEXTS = {
    de: { booked: "belegt" },
    en: { booked: "booked" },
  };

  // "Studio 1 belegt". The name stays text: nothing here escapes or interprets it.
  function blockText(lang, name) {
    var t = lang === "de" ? TEXTS.de : TEXTS.en;
    return name + " " + t.booked;
  }

  return { blockText: blockText };
})();
