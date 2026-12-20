// The layout of the availability page (ADR 0026, amendment "entries, lanes and colours"): the blocks of a studio's
// lane, the kind of calendar, the legend, the tap line and the small DOM helpers. One classic script, inlined into
// the page after labels.js and before calendar.js: it defines the global OH3Layout with pure functions (tested with
// node, js-tests/). Names and colours reach the page only through the DOM API: text nodes, setAttribute and
// style.setProperty of a validated "#rrggbb", never as HTML.
var OH3Layout = (function () {
  "use strict";

  // "#rrggbb", the only colour the page takes from the file.
  function isColour(text) {
    return typeof text === "string" && /^#[0-9a-fA-F]{6}$/.test(text);
  }

  // The blocks of one studio's items on one day (each { from, until } in minutes): items that share an instant are
  // one block, items that only touch stay two. Sorted by start; the input is not changed.
  function mergeLane(items) {
    var sorted = items
      .map(function (item) {
        return { from: item.from, until: item.until };
      })
      .sort(function (a, b) {
        return a.from - b.from || a.until - b.until;
      });
    var blocks = [];
    sorted.forEach(function (item) {
      var last = blocks[blocks.length - 1];
      if (last && item.from < last.until) {
        last.until = Math.max(last.until, item.until);
      } else {
        blocks.push(item);
      }
    });
    return blocks;
  }

  // One lane per studio in the file's order: the merged blocks of that studio's items (each { from, until, studio }).
  // Studios never merge.
  function lanesOf(items, count) {
    var lanes = [];
    for (var studio = 0; studio < count; studio++) {
      lanes.push(
        mergeLane(
          items.filter(function (item) {
            return item.studio === studio;
          })
        )
      );
    }
    return lanes;
  }

  // "combined" for the calendar of several studios, "own" for a studio's own.
  function kindOf(data) {
    return data.studios.length > 1 ? "combined" : "own";
  }

  // The legend's entries: each studio's name and colour, in the file's order.
  function legendItems(data) {
    return data.studios.map(function (studio) {
      return { name: studio.name, color: studio.color };
    });
  }

  return {
    isColour: isColour,
    mergeLane: mergeLane,
    lanesOf: lanesOf,
    kindOf: kindOf,
    legendItems: legendItems,
  };
})();
