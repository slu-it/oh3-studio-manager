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

  // Every lane's blocks cut to `low`..`high` (minutes) for drawing: { from, until, real: { from, until } }, the
  // real times as the merge made them. A block with nothing left inside is dropped.
  function cutLanes(lanes, low, high) {
    return lanes.map(function (blocks) {
      var cut = [];
      blocks.forEach(function (block) {
        var from = Math.max(block.from, low);
        var until = Math.min(block.until, high);
        if (from < until) {
          cut.push({ from: from, until: until, real: { from: block.from, until: block.until } });
        }
      });
      return cut;
    });
  }

  // A studio of the file: its name and its two colours, "#rrggbb" each.
  function isStudio(studio) {
    return (
      studio !== null &&
      typeof studio.name === "string" &&
      isColour(studio.color) &&
      isColour(studio.text)
    );
  }

  // A block shorter than this (minutes) shows no text: not even one line fits.
  var SHORT_BLOCK = 30;

  function percent(value) {
    return value + "%";
  }

  // Top and height in percent of the hours window.
  function blockGeometry(block, hours) {
    var start = hours[0] * 60;
    var span = (hours[1] - hours[0]) * 60;
    return { top: ((block.from - start) / span) * 100, height: ((block.until - block.from) / span) * 100 };
  }

  // "combined" for the calendar of several studios, "own" for a studio's own.
  function kindOf(data) {
    return data.studios.length > 1 ? "combined" : "own";
  }

  // The combined calendar's week view has no text in its blocks: its lanes are too thin.
  function showsText(data, view) {
    return !(kindOf(data) === "combined" && view === "week");
  }

  // Lane headers are for the combined calendar's day view only.
  function hasLaneHeads(data, view) {
    return kindOf(data) === "combined" && view === "day";
  }

  // The legend's entries: each studio's name and colour, in the file's order.
  function legendItems(data) {
    return data.studios.map(function (studio) {
      return { name: studio.name, color: studio.color };
    });
  }

  // The thin DOM part. Text only as text nodes, attributes only through setAttribute.
  function element(doc, tag, attributes, children) {
    var node = doc.createElement(tag);
    Object.keys(attributes || {}).forEach(function (key) {
      node.setAttribute(key, attributes[key]);
    });
    (children || []).forEach(function (child) {
      node.appendChild(typeof child === "string" ? doc.createTextNode(child) : child);
    });
    return node;
  }

  // A colour reaches a style only here, and only as "#rrggbb" (the file's colours are checked when it is loaded, too).
  function paint(node, property, colour) {
    if (isColour(colour)) {
      node.style.setProperty(property, colour);
    }
  }

  function swatch(doc, className, colour) {
    var node = element(doc, "span", { class: className });
    paint(node, "background-color", colour);
    return node;
  }

  // The small header of each lane under a day's header: a dot in the studio's colour and its name (cut with "…" by
  // the style). Without `studios` an empty row of the same height, so that the hour axis stays level with the days.
  function laneHeads(doc, studios) {
    if (!studios) {
      return element(doc, "div", { class: "laneheads spacer" });
    }
    return element(
      doc,
      "div",
      { class: "laneheads" },
      studios.map(function (studio) {
        return element(doc, "div", { class: "lanehead", title: studio.name }, [
          swatch(doc, "dot", studio.color),
          element(doc, "span", { class: "name" }, [studio.name]),
        ]);
      })
    );
  }

  // A block drawn over `part` ({ from, until } in minutes): its accessible name and tooltip are `label`, a tap shows
  // it. `ctx`: lang, data (the file), view, onTap (called with the label), labelOf(text, block).
  function drawnBlock(doc, ctx, part, label, children) {
    var geometry = blockGeometry(part, ctx.data.hours);
    var node = element(
      doc,
      "div",
      {
        class: part.until - part.from < SHORT_BLOCK ? "block short" : "block",
        role: "img",
        "aria-label": label,
        title: label,
        style: "top:" + percent(geometry.top) + ";height:" + percent(geometry.height),
      },
      children
    );
    node.addEventListener("click", function (event) {
      event.stopPropagation();
      ctx.onTap(label);
    });
    return node;
  }

  // One block of a studio's lane, in the studio's colours.
  function blockNode(doc, ctx, studio, block) {
    var text = OH3Labels.blockText(ctx.lang, studio.name);
    var node = drawnBlock(doc, ctx, block, ctx.labelOf(text, block), showsText(ctx.data, ctx.view) ? [text] : []);
    paint(node, "background-color", studio.color);
    paint(node, "color", studio.text);
    return node;
  }

  // The one block of a rest day, over all lanes: the neutral grey of the style, with the word also where studios'
  // blocks have no text.
  function restNode(doc, ctx, rest) {
    var text = OH3Labels.restText(ctx.lang);
    return drawnBlock(doc, ctx, rest, text, [text]);
  }

  // The lanes of a day (`model.lanes`): one per studio in the file's order, tinted with its colour.
  function lanesNode(doc, ctx, model) {
    return element(
      doc,
      "div",
      { class: "lanes" },
      model.lanes.map(function (blocks, index) {
        var studio = ctx.data.studios[index];
        var lane = element(
          doc,
          "div",
          { class: "lane" },
          blocks.map(function (block) {
            return blockNode(doc, ctx, studio, block);
          })
        );
        paint(lane, "--lane", studio.color);
        return lane;
      })
    );
  }

  // The legend: a swatch and the name of each studio, in the file's order.
  function legend(doc, data) {
    return element(
      doc,
      "div",
      { class: "legend" },
      legendItems(data).map(function (entry) {
        return element(doc, "div", { class: "legend-item" }, [swatch(doc, "swatch", entry.color), entry.name]);
      })
    );
  }

  // The line under the toolbar that shows the text of the block last tapped: a polite live region, built once.
  function tapLine(doc) {
    var node = element(doc, "div", { class: "tap", "aria-live": "polite" });
    function clear() {
      while (node.firstChild) {
        node.removeChild(node.firstChild);
      }
    }
    return {
      node: node,
      clear: clear,
      show: function (text) {
        clear();
        node.appendChild(doc.createTextNode(text));
      },
    };
  }

  return {
    element: element,
    percent: percent,
    blockGeometry: blockGeometry,
    lanesNode: lanesNode,
    restNode: restNode,
    paint: paint,
    laneHeads: laneHeads,
    legend: legend,
    tapLine: tapLine,
    isColour: isColour,
    isStudio: isStudio,
    mergeLane: mergeLane,
    lanesOf: lanesOf,
    cutLanes: cutLanes,
    kindOf: kindOf,
    showsText: showsText,
    hasLaneHeads: hasLaneHeads,
    legendItems: legendItems,
  };
})();
