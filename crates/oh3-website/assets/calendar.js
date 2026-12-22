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
      zones: { 1: "MEZ", 2: "MESZ" },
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
      zones: { 1: "CET", 2: "CEST" },
    },
  };

  var WEEK_FROM_WIDTH = 600;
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

  // What one day shows. "past": before today, shaded, no blocks. "nodata": outside from..until, shaded.
  // "open": busy blocks; the time before `pastUntil` is shaded. On a rest day (ADR 0028) every lane is empty and
  // `rest` is the drawn part, { from, until }: the hours, today from now; null where nothing is left and on every
  // other day.
  // `lanes` holds one list of blocks per studio, in the file's order: a studio's items that share an instant are
  // merged on their real times first, then each block is cut to the hours (and, today, to now) for drawing. A block
  // is { from, until, real: { from, until } }: what is drawn, and the real times that its label says.
  function dayModel(date, data, now) {
    var start = data.hours[0] * 60;
    var end = data.hours[1] * 60;
    var count = data.studios.length;
    if (date < now.date) {
      return { state: "past", date: date, pastUntil: end, rest: null, lanes: OH3Layout.lanesOf([], count) };
    }
    if (date < data.from || date > data.until) {
      return { state: "nodata", date: date, pastUntil: start, rest: null, lanes: OH3Layout.lanesOf([], count) };
    }
    var today = date === now.date;
    var pastUntil = today ? clamp(now.minutes, start, end) : start;
    var low = Math.max(start, today ? now.minutes : 0);
    if ((data.rest || []).indexOf(weekdayIndex(date)) !== -1) {
      var rest = low < end ? { from: low, until: end } : null;
      return { state: "open", date: date, pastUntil: pastUntil, rest: rest, lanes: OH3Layout.lanesOf([], count) };
    }
    var items = [];
    (data.busy[date] || []).forEach(function (part) {
      if (!Array.isArray(part)) {
        return;
      }
      var from = parseClock(part[0]);
      var until = parseClock(part[1]);
      if (from < until) {
        // An index that names no studio of the file lands in no lane.
        items.push({ from: from, until: until, studio: part[2] });
      }
    });
    return {
      state: "open",
      date: date,
      pastUntil: pastUntil,
      rest: null,
      lanes: OH3Layout.cutLanes(OH3Layout.lanesOf(items, count), low, end),
    };
  }

  // The block's accessible name: its text and its real times, whatever part of it is drawn.
  function blockLabel(text, block) {
    return text + " " + timeLabel(block.real.from) + "–" + timeLabel(block.real.until);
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

  // Berlin's offset from UTC in hours at noon UTC of `date`: on the day the clocks change (at 01:00 UTC) the new one.
  function berlinOffset(date) {
    return berlinNow(new Date(toMillis(date) + DAY_MS / 2)).minutes / 60 - 12;
  }

  // The zone of the times shown, for visitors elsewhere: "CET (UTC+1)". The clocks change on a Sunday, so that week
  // names its last day's zone too: "CET (UTC+1), Sun CEST (UTC+2)".
  function zoneLabel(lang, view, anchor) {
    var t = strings(lang);
    var days = visibleDays(view, anchor);
    var last = days[days.length - 1];
    function name(date) {
      var offset = berlinOffset(date);
      return t.zones[offset] + " (UTC+" + offset + ")";
    }
    var first = name(days[0]);
    return name(last) === first ? first : first + ", " + t.weekdays[weekdayIndex(last)] + " " + name(last);
  }

  // The `rest` of a file: weekdays as whole numbers, 0 = Monday .. 6 = Sunday.
  function isWeekdays(list) {
    return (
      Array.isArray(list) &&
      list.every(function (day) {
        return Number.isInteger(day) && day >= 0 && day <= 6;
      })
    );
  }

  function isValid(data) {
    return (
      typeof data === "object" &&
      data !== null &&
      data.version === 3 &&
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
      (data.rest === undefined || isWeekdays(data.rest)) &&
      Array.isArray(data.studios) &&
      data.studios.every(OH3Layout.isStudio) &&
      typeof data.busy === "object" &&
      data.busy !== null &&
      !Array.isArray(data.busy) &&
      Object.keys(data.busy).every(function (date) {
        return Array.isArray(data.busy[date]);
      })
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
  var element = OH3Layout.element;

  function column(doc, lang, date, data, now, view, onTap) {
    var model = dayModel(date, data, now);
    var rows = data.hours[1] - data.hours[0];
    var ctx = { lang: lang, data: data, view: view, onTap: onTap, labelOf: blockLabel };
    var body = element(doc, "div", { class: "body state-" + model.state, style: "--rows:" + rows }, [
      OH3Layout.lanesNode(doc, ctx, model),
    ]);
    if (model.rest) {
      body.appendChild(OH3Layout.restNode(doc, ctx, model.rest));
    }
    var shaded = (model.pastUntil - data.hours[0] * 60) / (rows * 60);
    if (model.state !== "open") {
      body.appendChild(element(doc, "div", { class: "shade", style: "top:0;height:100%" }));
    } else if (shaded > 0) {
      body.appendChild(element(doc, "div", { class: "shade", style: "top:0;height:" + OH3Layout.percent(shaded * 100) }));
    }
    var head = element(doc, "div", { class: "head" + (date === now.date ? " today" : "") }, [dayLabel(lang, date)]);
    var parts = OH3Layout.hasLaneHeads(data, view) ? [head, OH3Layout.laneHeads(doc, data.studios), body] : [head, body];
    return element(doc, "div", { class: "col" }, parts);
  }

  function axis(doc, data, view) {
    var hours = data.hours;
    var body = element(doc, "div", { class: "body", style: "--rows:" + (hours[1] - hours[0]) });
    for (var hour = hours[0]; hour <= hours[1]; hour++) {
      var top = ((hour - hours[0]) / (hours[1] - hours[0])) * 100;
      body.appendChild(element(doc, "span", { class: "hour", style: "top:" + OH3Layout.percent(top) }, [timeLabel(hour * 60)]));
    }
    var head = element(doc, "div", { class: "head" }, ["\u00a0"]);
    var parts = OH3Layout.hasLaneHeads(data, view) ? [head, OH3Layout.laneHeads(doc), body] : [head, body];
    return element(doc, "div", { class: "col axis" }, parts);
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
    var tap = OH3Layout.tapLine(doc);
    // A click on a block shows its text (and stops here); a click anywhere else in the grid clears the line.
    gridHost.addEventListener("click", tap.clear);

    function go(direction) {
      return function () {
        state.anchor = step(state.view, state.anchor, direction, state.today, state.data.until);
        tap.clear();
        update();
      };
    }

    function setView(view) {
      return function () {
        state.view = view;
        tap.clear();
        update();
      };
    }

    function buildBar() {
      bar.back = button("‹", go(-1), { "aria-label": t.previous });
      bar.forward = button("›", go(1), { "aria-label": t.next });
      bar.today = button(t.today, function () {
        state.anchor = state.today;
        tap.clear();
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
        bar.range.appendChild(doc.createTextNode(text + " · "));
        bar.range.appendChild(element(doc, "span", { class: "zone" }, [zoneLabel(lang, state.view, state.anchor)]));
      }
      var days = visibleDays(state.view, state.anchor);
      var columns = [axis(doc, data, state.view)].concat(
        days.map(function (date) {
          return column(doc, lang, date, data, now, state.view, tap.show);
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
        show(element(doc, "div", { class: "cal" }, [buildBar(), tap.node, gridHost, OH3Layout.legend(doc, data)]));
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
    blockLabel: blockLabel,
    dayLabel: dayLabel,
    rangeLabel: rangeLabel,
    zoneLabel: zoneLabel,
    isValid: isValid,
    loadCalendar: loadCalendar,
    start: start,
  };
})();
