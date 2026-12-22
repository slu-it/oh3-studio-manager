// The text of a block (ADR 0026): the studio's name and "booked", or the word of a rest day (ADR 0028). One classic
// script, inlined into the page before layout.js and calendar.js: it defines the global OH3Labels with pure functions
// (tested with node, js-tests/).
var OH3Labels = (function () {
  "use strict";

  var TEXTS = {
    de: { booked: "belegt", rest: "Ruhetag" },
    en: { booked: "booked", rest: "Closed" },
  };

  // "Studio 1 belegt". The name stays text: nothing here escapes or interprets it.
  function blockText(lang, name) {
    var t = lang === "de" ? TEXTS.de : TEXTS.en;
    return name + " " + t.booked;
  }

  // What a rest day's block says, in its text, tooltip, name and tap line.
  function restText(lang) {
    return lang === "de" ? TEXTS.de.rest : TEXTS.en.rest;
  }

  return { blockText: blockText, restText: restText };
})();
