// The availability calendar of one studio or of all studios together (ADR 0026). One classic script, inlined into
// the page: it defines the global OH3Calendar with pure functions (tested with node, js-tests/) and starts itself
// only in a browser.
var OH3Calendar = (function () {
  "use strict";

  var TEXTS = {
    de: {
      today: "Heute",
      day: "Tag",
      week: "Woche",
      previous: "Zurück",
      next: "Weiter",
      view: "Ansicht",
      loading: "Kalender wird geladen …",
      failed: "Der Kalender konnte nicht geladen werden.",
      weekdays: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
      weekdaysLong: ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
      months: ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"],
    },
    en: {
      today: "Today",
      day: "Day",
      week: "Week",
      previous: "Previous",
      next: "Next",
      view: "View",
      loading: "Loading the calendar …",
      failed: "The calendar could not be loaded.",
      weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
      weekdaysLong: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
      months: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    },
  };

  var WEEK_FROM_WIDTH = 600;
  // A block shorter than this (minutes) shows no text: not even one line fits.
  var SHORT_BLOCK = 30;
  var DAY_MS = 86400000;

  function strings(lang) {
    return lang === "de" ? TEXTS.de : TEXTS.en;
  }

  // German where the visitor's language starts with "de", else English.
  function languageFor(tag) {
    return typeof tag === "string" && tag.toLowerCase().indexOf("de") === 0 ? "de" : "en";
  }

  // The week where the frame is at least 600 px wide, else the day.
  function firstView(width) {
    return width >= WEEK_FROM_WIDTH ? "week" : "day";
  }

  // "Now" on Berlin's clock, from any instant: { date: "YYYY-MM-DD", minutes since midnight }.
  function berlinNow(instant) {
    var parts = new Intl.DateTimeFormat("en-US", {
      timeZone: "Europe/Berlin",
      hourCycle: "h23",
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    }).formatToParts(instant);
    var found = {};
    parts.forEach(function (part) {
      found[part.type] = part.value;
    });
    return {
      date: found.year + "-" + found.month + "-" + found.day,
      minutes: (Number(found.hour) % 24) * 60 + Number(found.minute),
    };
  }

  // Dates are "YYYY-MM-DD" strings; arithmetic runs on UTC midnights, never on the visitor's zone.
  function toMillis(date) {
    var p = date.split("-");
    return Date.UTC(Number(p[0]), Number(p[1]) - 1, Number(p[2]));
  }

  function pad(number) {
    return (number < 10 ? "0" : "") + number;
  }

  function fromMillis(millis) {
    var d = new Date(millis);
    return d.getUTCFullYear() + "-" + pad(d.getUTCMonth() + 1) + "-" + pad(d.getUTCDate());
  }

  function addDays(date, days) {
    return fromMillis(toMillis(date) + days * DAY_MS);
  }

  // 0 = Monday .. 6 = Sunday.
  function weekdayIndex(date) {
    return (new Date(toMillis(date)).getUTCDay() + 6) % 7;
  }

  function mondayOf(date) {
    return addDays(date, -weekdayIndex(date));
  }

  function visibleDays(view, anchor) {
    if (view !== "week") {
      return [anchor];
    }
    var monday = mondayOf(anchor);
    var days = [];
    for (var i = 0; i < 7; i++) {
      days.push(addDays(monday, i));
    }
    return days;
  }

  function clamp(value, low, high) {
    return value < low ? low : value > high ? high : value;
  }

  // The anchor of a view held within the limits: the day view from today to `until`, the week view (a Monday)
  // from the current week to the week of `until`.
  function normalize(view, anchor, today, until) {
    var low = view === "week" ? mondayOf(today) : today;
    var high = view === "week" ? mondayOf(until) : until;
    if (high < low) {
      high = low;
    }
    return clamp(view === "week" ? mondayOf(anchor) : anchor, low, high);
  }

  function canGoBack(view, anchor, today) {
    return view === "week" ? mondayOf(anchor) > mondayOf(today) : anchor > today;
  }

  function canGoForward(view, anchor, until) {
    return view === "week" ? mondayOf(anchor) < mondayOf(until) : anchor < until;
  }

  function step(view, anchor, direction, today, until) {
    var days = view === "week" ? 7 : 1;
    return normalize(view, addDays(anchor, direction * days), today, until);
  }

  // "09:30" -> 570, "24:00" -> 1440, anything else NaN.
  function parseClock(text) {
    var match = /^(\d\d):(\d\d)$/.exec(String(text));
    return match ? Number(match[1]) * 60 + Number(match[2]) : NaN;
  }

  function timeLabel(minutes) {
    return pad(Math.floor(minutes / 60)) + ":" + pad(minutes % 60);
  }

  // The indices of a part that name one of the file's `count` studios, each once, in the part's order.
  function studioIndices(list, count) {
    if (!Array.isArray(list)) {
      return [];
    }
    return list.filter(function (index, position) {
      return Number.isInteger(index) && index >= 0 && index < count && list.indexOf(index) === position;
    });
  }

  // What one day shows. "past": before today, shaded, no blocks. "nodata": outside from..until, shaded.
  // "open": busy blocks clipped to the hours (and, today, to now); the time before `pastUntil` is shaded.
  function dayModel(date, data, now) {
    var start = data.hours[0] * 60;
    var end = data.hours[1] * 60;
    if (date < now.date) {
      return { state: "past", date: date, pastUntil: end, blocks: [] };
    }
    if (date < data.from || date > data.until) {
      return { state: "nodata", date: date, pastUntil: start, blocks: [] };
    }
    var today = date === now.date;
    var model = { state: "open", date: date, pastUntil: today ? clamp(now.minutes, start, end) : start, blocks: [] };
    (data.busy[date] || []).forEach(function (part) {
      var from = Math.max(parseClock(part[0]), start, today ? now.minutes : 0);
      var until = Math.min(parseClock(part[1]), end);
      var studios = studioIndices(part[2], data.studios.length);
      if (from < until && studios.length > 0) {
        model.blocks.push({ from: from, until: until, studios: studios });
      }
    });
    return model;
  }

  // Top and height in percent of the hours window.
  function blockGeometry(block, hours) {
    var start = hours[0] * 60;
    var span = (hours[1] - hours[0]) * 60;
    return { top: ((block.from - start) / span) * 100, height: ((block.until - block.from) / span) * 100 };
  }

  // The block's accessible name: its text and the times.
  function blockLabel(text, block) {
    return text + " " + timeLabel(block.from) + "–" + timeLabel(block.until);
  }

  function parts(date) {
    var p = date.split("-");
    return { year: Number(p[0]), month: Number(p[1]), day: Number(p[2]) };
  }

  function dayLabel(lang, date) {
    var t = strings(lang);
    var p = parts(date);
    var weekday = t.weekdays[weekdayIndex(date)];
    return lang === "de" ? weekday + " " + pad(p.day) + "." + pad(p.month) + "." : weekday + " " + p.day + " " + t.months[p.month - 1];
  }

  function fullDate(lang, date) {
    var p = parts(date);
    return lang === "de"
      ? pad(p.day) + "." + pad(p.month) + "." + p.year
      : p.day + " " + strings(lang).months[p.month - 1] + " " + p.year;
  }

  // The title of the toolbar: the date of the day view, the range of the week view.
  function rangeLabel(lang, view, anchor) {
    var t = strings(lang);
    if (view !== "week") {
      return t.weekdaysLong[weekdayIndex(anchor)] + ", " + fullDate(lang, anchor);
    }
    var monday = mondayOf(anchor);
    var sunday = addDays(monday, 6);
    if (lang === "de") {
      var first = parts(monday);
      return pad(first.day) + "." + pad(first.month) + ".–" + fullDate(lang, sunday);
    }
    return fullDate(lang, monday) + " – " + fullDate(lang, sunday);
  }

  function isValid(data) {
    return (
      typeof data === "object" &&
      data !== null &&
      data.version === 2 &&
      typeof data.from === "string" &&
      /^\d{4}-\d\d-\d\d$/.test(data.from) &&
      typeof data.until === "string" &&
      /^\d{4}-\d\d-\d\d$/.test(data.until) &&
      Array.isArray(data.hours) &&
      data.hours.length === 2 &&
      Number.isInteger(data.hours[0]) &&
      Number.isInteger(data.hours[1]) &&
      data.hours[0] >= 0 &&
      data.hours[0] < data.hours[1] &&
      data.hours[1] <= 24 &&
      Array.isArray(data.studios) &&
      data.studios.every(function (name) {
        return typeof name === "string";
      }) &&
      typeof data.busy === "object" &&
      data.busy !== null &&
      !Array.isArray(data.busy)
    );
  }

  // The query defeats proxies and CDNs, no-store the browser's cache, whatever the server's headers say.
  function loadCalendar(name) {
    return Promise.resolve()
      .then(function () {
        return fetch(name + "?t=" + Date.now(), { cache: "no-store" });
      })
      .then(function (response) {
        if (!response.ok) {
          throw new Error("HTTP " + response.status);
        }
        return response.json();
      })
      .then(function (data) {
        if (!isValid(data)) {
          throw new Error("unexpected data");
        }
        return data;
      });
  }

  // The thin DOM part.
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

  function percent(value) {
    return value + "%";
  }

  function column(doc, lang, date, data, now) {
    var model = dayModel(date, data, now);
    var rows = data.hours[1] - data.hours[0];
    var body = element(doc, "div", { class: "body state-" + model.state, style: "--rows:" + rows });
    var shaded = (model.pastUntil - data.hours[0] * 60) / (rows * 60);
    if (model.state !== "open") {
      body.appendChild(element(doc, "div", { class: "shade", style: "top:0;height:100%" }));
    } else if (shaded > 0) {
      body.appendChild(element(doc, "div", { class: "shade", style: "top:0;height:" + percent(shaded * 100) }));
    }
    model.blocks.forEach(function (block) {
      var geometry = blockGeometry(block, data.hours);
      var text = OH3Labels.bookedText(lang, data.studios, block.studios);
      body.appendChild(
        element(
          doc,
          "div",
          {
            class: block.until - block.from < SHORT_BLOCK ? "block short" : "block",
            role: "img",
            "aria-label": blockLabel(text, block),
            title: text,
            style: "top:" + percent(geometry.top) + ";height:" + percent(geometry.height),
          },
          [text]
        )
      );
    });
    var head = element(doc, "div", { class: "head" + (date === now.date ? " today" : "") }, [dayLabel(lang, date)]);
    return element(doc, "div", { class: "col" }, [head, body]);
  }

  function axis(doc, hours) {
    var body = element(doc, "div", { class: "body", style: "--rows:" + (hours[1] - hours[0]) });
    for (var hour = hours[0]; hour <= hours[1]; hour++) {
      var top = ((hour - hours[0]) / (hours[1] - hours[0])) * 100;
      body.appendChild(element(doc, "span", { class: "hour", style: "top:" + percent(top) }, [timeLabel(hour * 60)]));
    }
    return element(doc, "div", { class: "col axis" }, [element(doc, "div", { class: "head" }, ["\u00a0"]), body]);
  }

  function start(doc, win) {
    var root = doc.getElementById("oh3-calendar");
    var jsonName = doc.body.getAttribute("data-json");
    var lang = languageFor(win.navigator.language);
    var t = strings(lang);
    var state = { data: null, view: firstView(win.innerWidth), anchor: null, today: null, rangeText: null };
    doc.documentElement.setAttribute("lang", lang);

    function show(node) {
      while (root.firstChild) {
        root.removeChild(root.firstChild);
      }
      root.appendChild(node);
    }

    function button(label, onclick, attributes) {
      var node = element(doc, "button", Object.assign({ type: "button" }, attributes), [label]);
      node.addEventListener("click", onclick);
      return node;
    }

    // The toolbar is built once and updated in place: a redraw must neither drop the keyboard focus nor
    // recreate the live region (which would never be announced).
    var bar = {};
    var gridHost = element(doc, "div", { class: "grid-host" });

    function go(direction) {
      return function () {
        state.anchor = step(state.view, state.anchor, direction, state.today, state.data.until);
        update();
      };
    }

    function setView(view) {
      return function () {
        state.view = view;
        update();
      };
    }

    function buildBar() {
      bar.back = button("‹", go(-1), { "aria-label": t.previous });
      bar.forward = button("›", go(1), { "aria-label": t.next });
      bar.today = button(t.today, function () {
        state.anchor = state.today;
        update();
      });
      bar.day = button(t.day, setView("day"), { "aria-pressed": "false" });
      bar.week = button(t.week, setView("week"), { "aria-pressed": "false" });
      bar.range = element(doc, "div", { class: "range", "aria-live": "polite" });
      return element(doc, "div", { class: "bar" }, [
        element(doc, "div", { class: "nav" }, [bar.back, bar.today, bar.forward]),
        bar.range,
        element(doc, "div", { class: "toggle", role: "group", "aria-label": t.view }, [bar.day, bar.week]),
      ]);
    }

    function setDisabled(node, disabled) {
      if (disabled) {
        node.setAttribute("disabled", "");
      } else {
        node.removeAttribute("disabled");
      }
    }

    function update() {
      var now = berlinNow(new Date());
      var data = state.data;
      state.today = now.date;
      state.anchor = normalize(state.view, state.anchor || now.date, now.date, data.until);
      setDisabled(bar.back, !canGoBack(state.view, state.anchor, now.date));
      setDisabled(bar.forward, !canGoForward(state.view, state.anchor, data.until));
      bar.day.setAttribute("aria-pressed", String(state.view === "day"));
      bar.week.setAttribute("aria-pressed", String(state.view === "week"));
      var text = rangeLabel(lang, state.view, state.anchor);
      if (text !== state.rangeText) {
        state.rangeText = text;
        while (bar.range.firstChild) {
          bar.range.removeChild(bar.range.firstChild);
        }
        bar.range.appendChild(doc.createTextNode(text));
      }
      var days = visibleDays(state.view, state.anchor);
      var columns = [axis(doc, data.hours)].concat(
        days.map(function (date) {
          return column(doc, lang, date, data, now);
        })
      );
      while (gridHost.firstChild) {
        gridHost.removeChild(gridHost.firstChild);
      }
      gridHost.appendChild(element(doc, "div", { class: "grid", style: "--days:" + days.length }, columns));
    }

    show(element(doc, "p", { class: "message" }, [t.loading]));
    loadCalendar(jsonName).then(
      function (data) {
        state.data = data;
        show(element(doc, "div", { class: "cal" }, [buildBar(), gridHost]));
        update();
        // "Now" moves on while the page stays open: the grid is drawn again.
        win.setInterval(update, 30000);
      },
      function () {
        show(element(doc, "p", { class: "message", role: "alert" }, [t.failed]));
      }
    );
  }

  if (typeof document !== "undefined") {
    start(document, window);
  }

  return {
    strings: strings,
    languageFor: languageFor,
    firstView: firstView,
    berlinNow: berlinNow,
    addDays: addDays,
    weekdayIndex: weekdayIndex,
    mondayOf: mondayOf,
    visibleDays: visibleDays,
    normalize: normalize,
    canGoBack: canGoBack,
    canGoForward: canGoForward,
    step: step,
    timeLabel: timeLabel,
    dayModel: dayModel,
    blockGeometry: blockGeometry,
    blockLabel: blockLabel,
    dayLabel: dayLabel,
    rangeLabel: rangeLabel,
    isValid: isValid,
    loadCalendar: loadCalendar,
    start: start,
  };
})();
