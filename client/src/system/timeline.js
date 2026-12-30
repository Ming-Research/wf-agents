import { machineBand } from './machine';
// The charts share one window and two selections. Keep their SVG nodes, pointer
// capture and resize observers local to one view, even while a report is open.
import styles from '../styles/timeline.css?inline';
import { SYSTEM_TIMELINE as labels } from '../works/words';

export function mountTimeline(host, db, request, openDetails, changes) {
  const shadow = host.shadowRoot || host.attachShadow({ mode: 'open' });
  shadow.innerHTML = labels.markup;
  const sheet = document.createElement('style');
  sheet.textContent = styles;
  shadow.prepend(sheet);
  const $ = (id) => shadow.getElementById(id);
  const controller = new AbortController();
  const listen = (node, name, listener, options = {}) =>
    node.addEventListener(name, listener, {
      ...(typeof options === 'boolean' ? { capture: options } : options),
      signal: controller.signal,
    });
  const zone = new Intl.DateTimeFormat('en-US', { timeZoneName: 'short' })
    .formatToParts()
    .find((p) => p.type === 'timeZoneName');
  $('zone-name').textContent = zone?.value;
  $('more-details').onclick = openDetails;
  const H = 3600000,
    D = 24 * H;
  let cut = db.cut;
  const C = [
    'var(--flow-line-1)',
    'var(--flow-line-2)',
    'var(--flow-line-3)',
    'var(--flow-line-4)',
    'var(--flow-line-5)',
    'var(--agent-runtime)',
  ];
  const grid = 'var(--gridline)',
    ink = 'var(--text)',
    axisCol = 'var(--muted)',
    blue = 'var(--measure)',
    tint = 'var(--meter)';
  const width = () => Math.round($('activity').getBoundingClientRect().width);
  const cap = (x, a, b) => Math.max(a, Math.min(x, b)),
    sum = (xs) => xs.reduce((a, b) => a + b, 0),
    padded = (n) => String(n).padStart(2, '0');
  const dollars = (x, places = 2) =>
    '$' + (x / 1e6).toLocaleString('en-US', { minimumFractionDigits: places, maximumFractionDigits: places });
  const short = (n) =>
    n >= 1e9
      ? (n / 1e9).toFixed(1) + 'B'
      : n >= 1e6
        ? (n / 1e6).toFixed(1) + 'M'
        : n >= 1e3
          ? (n / 1e3).toFixed(1) + 'K'
          : String(n);
  const duration = (v) =>
    v == null
      ? '—'
      : v === 0
        ? '0s'
        : v < 1000
          ? '<1s'
          : v < 60000
            ? Math.round(v / 1000) + 's'
            : v < 3600000
              ? Math.floor(v / 60000) + 'm ' + Math.floor((v % 60000) / 1000) + 's'
              : Math.floor(v / 3600000) + 'h ' + Math.floor((v % 3600000) / 60000) + 'm';
  const date = (t) => new Date(cut + t);
  function hm(t) {
    let d = date(t);
    return padded(d.getHours()) + ':' + padded(d.getMinutes());
  }
  function hms(t) {
    return hm(t) + ':' + padded(date(t).getSeconds());
  }
  function md(t) {
    return date(t).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
  }
  function stamp(t) {
    return md(t) + ' ' + hm(t);
  }
  function interval(a, b) {
    if (b - a >= D) return md(a) + ' – ' + md(b);
    const clock = b - a < MIN ? hms : hm;
    return clock(a) + '–' + clock(b);
  }
  function esc(t) {
    return String(t).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
  }
  function text(x, y, t, a = 'start', cls = '', color = '') {
    return (
      '<text x="' +
      x +
      '" y="' +
      y +
      '" text-anchor="' +
      a +
      '" class="' +
      cls +
      '"' +
      (color ? labels.markStyleFill + color + '"' : '') +
      '>' +
      esc(t) +
      '</text>'
    );
  }
  function rect(x, y, w, h, c = blue, o = 1) {
    return (
      '<rect x="' +
      x +
      '" y="' +
      y +
      '" width="' +
      Math.max(0, w) +
      '" height="' +
      Math.max(0, h) +
      '" fill="' +
      c +
      '" opacity="' +
      o +
      '"/>'
    );
  }
  function line(x, y, X, Y, c = grid, w = 1, o = 1, d = '') {
    return (
      '<line x1="' +
      x +
      '" y1="' +
      y +
      '" x2="' +
      X +
      '" y2="' +
      Y +
      '" stroke="' +
      c +
      '" stroke-width="' +
      w +
      '" opacity="' +
      o +
      '" stroke-dasharray="' +
      d +
      '"/>'
    );
  }
  function circle(x, y, r, c) {
    return labels.markCircleCx + x + '" cy="' + y + '" r="' + r + '" fill="' + c + '"/>';
  }
  function path(d, c, w = 1.5, dash = '', fill = 'none', opacity = 1) {
    return (
      '<path d="' +
      d +
      '" stroke="' +
      c +
      '" stroke-width="' +
      w +
      '" stroke-dasharray="' +
      dash +
      labels.markStrokeLinejoinRoundStrokeLinecapRoundFill +
      fill +
      '" opacity="' +
      opacity +
      '"/>'
    );
  }
  function word(t, cl = '') {
    return labels.markSpanClass + cl + '">' + esc(t) + '</span>';
  }
  function work(w) {
    return (
      labels.markAClassWorkHrefWorks +
      w +
      labels.markTargetBlankRelNoopenerTitleOpenW +
      w +
      labels.markInTheConsoleW +
      w +
      '</a>'
    );
  }
  function projectOf(w) {
    return db.projects[db.works[w][0]];
  }
  const passes = (w) => project < 0 || db.works[w][0] === project;
  let days = 1,
    project = -1,
    usage = 0,
    page = 0,
    highlight = -1,
    selected = -1,
    ranking = -1;
  let W,
    L,
    R,
    compact,
    narrow,
    medium,
    start = -D,
    step,
    slices,
    columns,
    bucketOrigin,
    pinned = 0,
    pinnedSample = 0,
    sampleStep,
    sampleOrigin,
    begin = -D,
    finish = 0,
    workRows,
    averages,
    funding,
    summaries,
    ranked,
    history,
    view,
    historyBox,
    hours = [],
    bins = [],
    motion = [],
    allWork,
    missingCost;
  let countRows = 8,
    rankScale;
  let timeMark = null,
    workMark = null,
    workID = null;
  const showValue = (v) => (usage ? short(v) : v > 0 && v < 5000 ? '<$0.01' : dollars(v));
  function sliceName(v) {
    const m = v / 60000;
    return m >= 1440 && m % 1440 === 0
      ? m / 1440 + ' d'
      : m >= 60 && m % 60 === 0
        ? m / 60 + ' h'
        : m >= 1
          ? +m.toFixed(1) + labels.min
          : +(v / 1000).toFixed(1) + ' s';
  }
  // Keep the selected window exact. Clip both ends of the clock grid.
  function clockStart(t, unit) {
    const local = cut + t - date(t).getTimezoneOffset() * MIN;
    return t - (local - Math.floor(local / unit) * unit);
  }
  function columnStep(span) {
    // default: Use a minute for windows too short to show twelve five-minute columns.
    return ([60, 30, 15, 5].find((m) => span >= 12 * m * MIN) ?? 1) * MIN;
  }
  function binAt(t) {
    return cap(Math.floor((t - bucketOrigin) / step), 0, slices - 1);
  }
  function binIndex(fraction) {
    return binAt(start + fraction * (finish - start));
  }
  function binLeft(i) {
    return (bins[i].from - start) / step;
  }
  function binWidth(i) {
    return (bins[i].until - bins[i].from) / step;
  }
  function binCenter(i) {
    return binLeft(i) + binWidth(i) / 2;
  }
  function binLabel(i) {
    const { from, until } = bins[i];
    return (days > 1 ? md(from) + ' · ' : '') + interval(from, until);
  }
  function bandAt(i, left, right, y, height, opacity) {
    if (i < 0) return '';
    const dx = (right - left) / columns;
    const x = left + binLeft(i) * dx,
      w = dx * binWidth(i);
    return w < 4 ? line(x + w / 2, y, x + w / 2, y + height, blue, 1, 0.75) : rect(x, y, w, height, blue, opacity);
  }
  const table = (title, stamp, value) =>
    labels.markSpanTitle + esc(title) + '">' + esc(stamp) + labels.markSpanClassNum + esc(value) + '</span></span>';
  function buttons(id, list, index, callback) {
    $(id).replaceChildren();
    list.forEach((name, i) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = name;
      b.setAttribute('aria-pressed', String(index === i));
      b.title = name;
      b.onclick = () => {
        for (const n of $(id).children) n.setAttribute('aria-pressed', String(b === n));
        callback(i);
      };
      $(id).append(b);
    });
  }
  function projects() {
    $('project').replaceChildren(new Option(labels.allProjects, '-1'));
    db.projects.forEach((p, j) => $('project').add(new Option(p, j)));
    $('project').value = String(project);
  }
  projects();
  $('project').onchange = () => {
    project = Number($('project').value);
    scopeSignature = '';
    reset();
    revealPlots();
  };
  buttons('period', ['24h', '7d', '4w', labels.all], 0, (i) => {
    scope = null;
    setWindow(finish - ranges[i], finish);
    timeline();
  });
  buttons('usage', [labels.cost, labels.uncachedInput, labels.compactions], 0, (i) => {
    if (usage !== i) {
      usage = i;
      page = 0;
      switchPlot('ranks', rankChart);
    }
  });

  $('prev').onclick = () => {
    page--;
    switchPlot('ranks', rankChart);
  };
  $('next').onclick = () => {
    page++;
    switchPlot('ranks', rankChart);
  };
  const MIN = 60000,
    minSpan = 5 * MIN;
  let lookback = db.first;
  const ranges = [D, 7 * D, 28 * D, -lookback];
  let frame = null,
    scope = null,
    scopeSignature = '',
    gesture = null;
  let zoomTrail = [];
  let wheelAt = 0,
    wheelRemainder = 0,
    wheelPlot = null,
    wheelAxis = null,
    wheelModifier = null;
  function spanName(ms) {
    const minutes = Math.round(ms / MIN);
    if (minutes % 10080 === 0 && minutes >= 20160) return minutes / 10080 + 'w';
    if (minutes % 1440 === 0 && minutes > 1440) return minutes / 1440 + 'd';
    if (minutes >= 1440 && minutes % 1440)
      return (
        Math.floor(minutes / 1440) +
        'd ' +
        Math.floor((minutes % 1440) / 60) +
        'h' +
        (minutes % 60 ? ' ' + (minutes % 60) + 'm' : '')
      );
    return (
      (minutes >= 60 ? Math.floor(minutes / 60) + 'h' : '') +
      (minutes % 60 ? (minutes >= 60 ? ' ' : '') + (minutes % 60) + 'm' : '')
    );
  }
  function normalize(a, b) {
    const width = cap(Math.round((b - a) / MIN) * MIN, minSpan, -lookback);
    const end = cap(Math.round(b / MIN) * MIN, lookback + width, 0);
    return [end - width, end];
  }
  function setWindow(a, b, live = false, stepping = false) {
    const [lo, hi] = normalize(a, b);
    if (lo === start && hi === finish) return;
    if (lo < db.since) {
      request(cut + lo, cut + hi);
      return;
    }
    if (!stepping) zoomTrail = [];
    start = lo;
    finish = hi;
    if (!live) {
      flushRange();
      revealPlots();
      return;
    }
    if (!frame) frame = requestAnimationFrame(flushRange);
  }
  function flushRange() {
    cancelAnimationFrame(frame);
    frame = null;
    reset(false);
  }
  function moveWindow(sign) {
    const advance = sign * (finish - start);
    setWindow(start + advance, finish + advance);
  }
  function magnify(ratio, fraction = 0.5, live = false) {
    // Reverse an exact button step, even if the range hit an edge or had an odd minute count.
    if (!live && zoomTrail.length && zoomTrail.at(-1).ratio !== ratio) {
      const last = zoomTrail.pop();
      setWindow(last.start, last.finish, false, true);
      return;
    }
    const point = start + fraction * (finish - start);
    const width = cap(Math.round(((finish - start) * ratio) / MIN) * MIN, minSpan, -lookback);
    if (width === finish - start) return;
    if (!live) zoomTrail.push({ start, finish, ratio });
    setWindow(point - width * fraction, point + width * (1 - fraction), live, !live);
  }
  function showClock(id, t) {
    const el = $(id);
    el.innerHTML = esc(md(t)) + ' <b>' + hm(t) + '</b>';
    el.dateTime = new Date(cut + t).toISOString();
  }
  function newScope() {
    const span = finish - start;
    const space = Math.min(-db.since, span * (window.innerWidth < 580 ? 4 : 7));
    const a = cap(start - (space - span) / 2, db.since, -space);
    scope = [a, a + space];
  }
  // Use the same clock for axis marks, overview counts and plot intervals.
  function clockUnit(span, limit, min = MIN) {
    const target = Math.max(min, span / limit);
    const minutes = [
      1, 2, 5, 10, 15, 20, 30, 60, 120, 180, 240, 360, 480, 720, 1440, 2880, 4320, 5760, 10080, 20160, 40320,
    ];
    // default: For wider windows round the distance between ticks to whole days.
    return (minutes.find((m) => m * MIN >= target) ?? Math.ceil(target / D) * 1440) * MIN;
  }
  function clockTicks(a, b, width, limit, draw) {
    const span = b - a,
      unit = clockUnit(span, limit, span >= 2 * D ? D : MIN);
    let html = '';
    for (let t = clockStart(a, unit); t <= b; t += unit) {
      if (t < a) continue;
      const x = ((t - a) * width) / span,
        label = unit >= D ? md(t) : span > D && width > 480 ? stamp(t) : hm(t);
      const half = label.length * 3.5;
      html += draw(x, label, 'middle', cap(x, half, width - half));
    }
    return html;
  }
  function timeline() {
    const width = finish - start,
      zone = $('timescale'),
      w = zone.clientWidth;
    if (!w) return;
    const active = gesture?.moved;
    if (
      !scope ||
      (!active &&
        (width < (scope[1] - scope[0]) / 10 ||
          width > 0.72 * (scope[1] - scope[0]) ||
          start < scope[0] ||
          finish > scope[1]))
    )
      newScope();
    if (active) {
      scope = gesture.scope.slice();
      if (start < scope[0]) scope = [start, start + Math.min(-start, scope[1] - scope[0])];
      if (finish > scope[1]) scope = [Math.max(db.since, finish - (scope[1] - scope[0])), finish];
    }
    const [a, b] = scope,
      span = b - a,
      x = (t) => ((t - a) * w) / span;
    const track = $('lens').offsetHeight,
      sig = [a, b, w, track, project].join('/');
    if (sig !== scopeSignature) {
      scopeSignature = sig;
      const unit = clockUnit(span, cap(Math.round(w / 6), 24, 240)),
        base = clockStart(a, unit);
      const amounts = Array(Math.ceil((b - base) / unit)).fill(0);
      for (const r of allWork) if (r[0] >= a && r[0] < b) amounts[Math.floor((r[0] - base) / unit)]++;
      const peak = Math.max(1, ...amounts),
        edge = (i) => cap(base + i * unit, a, b);
      let bars = '';
      amounts.forEach((v, i) => {
        if (!v) return;
        const l = x(edge(i)),
          width = x(edge(i + 1)) - l,
          gap = Math.min(1, width * 0.2);
        bars += rect(
          l + gap / 2,
          track - 1 - ((track - 4) * v) / peak,
          width - gap,
          ((track - 4) * v) / peak,
          'currentColor',
        );
      });
      const limit = cap(Math.floor(w / (span < 2 * D && span > D ? 135 : 76)), 2, 14);
      const axis = clockTicks(
        a,
        b,
        w,
        limit,
        (px, label, anchor, tx) => line(px, 0, px, track, grid) + text(tx, track + 12, label, anchor),
      );
      const tip = $('overview-tip');
      const hideTip = () => tip.setAttribute('aria-hidden', 'true');
      hideTip();
      zone.onpointermove = (e) => {
        if (gesture || pinch || e.pointerType === 'touch') return hideTip();
        const px = cap(e.clientX - zone.getBoundingClientRect().left, 0, w);
        const i = cap(Math.floor((a + (px * span) / w - base) / unit), 0, amounts.length - 1);
        const t = edge(i),
          end = edge(i + 1),
          v = amounts[i];
        const label =
          md(t) === md(end) || (end - t < D && hm(end) === '00:00')
            ? md(t) + ' · ' + interval(t, end)
            : stamp(t) + ' – ' + stamp(end);
        tip.textContent = label + ' · ' + v + labels.mergedPR + (v === 1 ? '' : 's');
        tip.setAttribute('aria-hidden', 'false');
        tip.style.left = cap(px - tip.offsetWidth / 2, 0, Math.max(0, w - tip.offsetWidth)) + 'px';
      };
      zone.onpointerleave = zone.onpointerdown = hideTip;
      $('overview-bars').innerHTML =
        labels.markRectIdOverviewSelectedYHeight +
        track +
        labels.markClippathGIdVolume +
        bars +
        '</g></defs>' +
        rect(0, 0, w, track, 'var(--ground)') +
        axis +
        labels.markUseHrefVolumeStyleColor +
        axisCol +
        labels.markOpacityUseHrefVolumeStyleColor +
        blue +
        '" clip-path="url(#overview-clip)"/>' +
        line(0, 28.5, w, 28.5, axisCol, 1, 0.4);
    }
    const left = x(start),
      right = x(finish);
    $('overview-selected').setAttribute('x', left);
    $('overview-selected').setAttribute('width', right - left);
    $('lens').style.width = right - left + 'px';
    function position(id, t, px, lo, hi, value) {
      const el = $(id);
      el.style.left = px + 'px';
      el.setAttribute('aria-valuemin', (lo - lookback) / MIN);
      el.setAttribute('aria-valuemax', (hi - lookback) / MIN);
      el.setAttribute('aria-valuenow', (t - lookback) / MIN);
      el.setAttribute('aria-valuetext', value);
    }
    position('left-edge', start, left, lookback, finish - minSpan, stamp(start));
    position('right-edge', finish, right, start + minSpan, 0, stamp(finish));
    position('lens', start, left, lookback, -width, stamp(start) + ' – ' + stamp(finish));
    showClock('from', start);
    showClock('until', finish);
    $('duration').textContent = ranges.slice(0, 3).includes(width) ? '' : spanName(width);
    [...$('period').children].forEach((el, i) => el.setAttribute('aria-pressed', String(ranges[i] === width)));
    const atMin = start === lookback,
      atMax = finish === 0;
    $('time-before').disabled = atMin;
    $('time-after').disabled = $('latest').disabled = atMax;
    $('zoom-in').disabled = width <= minSpan;
    $('zoom-out').disabled = width >= -lookback;
    $('latest').title = atMax ? labels.showingTheLatestReading : labels.keepThisDurationAndMoveToTheLatest;
    for (const id of ['time-before', 'time-after']) {
      const older = id === 'time-before',
        edge = older ? atMin : atMax;
      const action = older ? labels.previous : labels.next;
      $(id).title = edge
        ? older
          ? labels.earliestAvailableWindow
          : labels.latestAvailableWindow
        : action + ' ' + spanName(width);
      $(id).setAttribute('aria-label', action + labels.window);
    }
  }
  $('time-before').onclick = () => moveWindow(-1);
  $('time-after').onclick = () => moveWindow(1);
  $('latest').onclick = () => setWindow(start - finish, 0);
  $('zoom-in').onclick = () => magnify(0.5);
  $('zoom-out').onclick = () => magnify(2);
  $('timescale').onkeydown = (e) => {
    const k = e.key,
      id = e.target.id;
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End', '+', '=', '-'].includes(k)) return;
    e.preventDefault();
    e.stopPropagation();
    const delta = (k === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? step : MIN);
    if (k === '+' || k === '=' || k === '-') magnify(k === '-' ? 2 : 0.5);
    else if (id === 'left-edge')
      setWindow(
        k === 'Home' ? lookback : k === 'End' ? finish - minSpan : cap(start + delta, lookback, finish - minSpan),
        finish,
      );
    else if (id === 'right-edge')
      setWindow(start, k === 'Home' ? start + minSpan : k === 'End' ? 0 : cap(finish + delta, start + minSpan, 0));
    else if (k === 'Home') setWindow(lookback, lookback + finish - start);
    else if (k === 'End') setWindow(start - finish, 0);
    else moveWindow(Math.sign(delta));
  };

  // One time window for the overview and every plot. Only the time axis accepts a gesture.
  const strip = $('timescale');
  function timeSurface(e) {
    if (e.target.closest('a,button,select,input')) return null;
    const el = e.target.closest('#timescale,.graph>svg,#runtime');
    if (!el) return null;
    const box = el.getBoundingClientRect();
    if (el === strip)
      return { name: strip.id, overview: true, left: box.left, width: box.width, span: scope[1] - scope[0] };
    const axis = el.querySelector('.time-axis');
    if (!axis) return null;
    const left = box.left + Number(axis.dataset.left),
      width = Number(axis.dataset.width);
    const guide = el.querySelector('.chart-guide');
    const handle = !!e.target.closest('.grip');
    if (!width || (!handle && (e.clientX < left || e.clientX > left + width))) return null;
    return {
      name: el.id || el.parentElement.id,
      overview: false,
      left,
      width,
      span: finish - start,
      svg: el,
      group: guide?.dataset.group,
      handle,
    };
  }
  function pointOf(e, chart) {
    return cap((e.clientX - chart.left) / chart.width, 0, 1);
  }
  function zoomFraction(x, chart) {
    return chart.overview ? cap((scope[0] + x * chart.span - start) / (finish - start), 0, 1) : x;
  }
  let pinch = null,
    down = null;
  const fingers = new Map();
  listen(
    shadow,
    'pointerdown',
    (e) => {
      if (e.button !== 0) return;
      down = null;
      const at = timeSurface(e);
      if (!at) return;
      hideGhost();
      down = { x: e.clientX, y: e.clientY, dragged: false };
      if (e.pointerType === 'touch') {
        fingers.set(e.pointerId, e.clientX);
        if (fingers.size === 2) {
          const [x, y] = [...fingers.values()];
          const position = cap(((x + y) / 2 - at.left) / at.width, 0, 1);
          const ratio = zoomFraction(position, at);
          down.dragged = true;
          delete host.dataset.sliding;
          pinch = {
            width: finish - start,
            distance: Math.max(5, Math.abs(x - y)),
            ratio,
            point: start + (finish - start) * ratio,
          };
          gesture = null;
          return;
        }
      }
      const target = e.target.closest('.handle,#lens');
      gesture = {
        ...at,
        id: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        lo: start,
        hi: finish,
        scope: scope.slice(),
        moved: false,
        // default: A press on the track outside a handle starts a selection.
        mode: at.overview ? target?.id || 'select' : at.handle ? 'cursor' : 'pan',
      };
    },
    true,
  );
  listen(
    shadow,
    'pointermove',
    (e) => {
      if (fingers.has(e.pointerId)) fingers.set(e.pointerId, e.clientX);
      if (pinch && fingers.size === 2) {
        const [x, y] = [...fingers.values()];
        const n = cap((pinch.width * pinch.distance) / Math.max(5, Math.abs(x - y)), minSpan, -lookback);
        setWindow(pinch.point - n * pinch.ratio, pinch.point + n * (1 - pinch.ratio), true);
        e.stopPropagation();
        return;
      }
      const g = gesture;
      if (!g || g.id !== e.pointerId) return;
      const dx = e.clientX - g.x,
        dy = e.clientY - g.y;
      if (!g.moved) {
        if (Math.abs(dy) > 5 && Math.abs(dy) > Math.abs(dx)) {
          gesture = null;
          return;
        }
        if (Math.abs(dx) < 4) return;
        if (down) down.dragged = true;
        g.moved = true;
        hideGhost();
        host.dataset.sliding = g.mode === 'cursor' ? 'cursor' : g.mode.endsWith('edge') ? 'edge' : 'move';
        shadow.querySelector('main').setPointerCapture(e.pointerId);
        window.getSelection()?.removeAllRanges();
      }
      e.preventDefault();
      e.stopPropagation();
      if (g.mode === 'cursor') {
        const t = pointTime(e, g);
        if (g.group === 'work') selectWork(nearestWork(t));
        else selectTime(t);
        return;
      }
      const [a, b] = g.scope,
        delta = (dx * g.span) / g.width;
      if (g.mode === 'pan') setWindow(g.lo - delta, g.hi - delta, true);
      else if (g.mode === 'lens') setWindow(g.lo + delta, g.hi + delta, true);
      else if (g.mode === 'left-edge') setWindow(cap(g.lo + delta, lookback, g.hi - minSpan), g.hi, true);
      else if (g.mode === 'right-edge') setWindow(g.lo, cap(g.hi + delta, g.lo + minSpan, 0), true);
      else {
        const first = a + ((g.x - g.left) * (b - a)) / g.width;
        const last = cap(first + delta, a, b);
        setWindow(Math.min(first, last), Math.max(first, last), true);
      }
    },
    { capture: true, passive: false },
  );
  function endDrag(e) {
    if (fingers.delete(e.pointerId) && fingers.size < 2) pinch = null;
    const g = gesture;
    if (g && g.id === e.pointerId) {
      if (g.moved && frame) flushRange();
      gesture = null;
      delete host.dataset.sliding;
      if (g.moved) {
        if (g.mode !== 'cursor') timeline();
        e.stopPropagation();
      } else if (g.mode === 'select' && e.type === 'pointerup') {
        const point = g.scope[0] + pointOf(e, g) * (g.scope[1] - g.scope[0]);
        const half = (g.hi - g.lo) / 2;
        setWindow(point - half, point + half);
      }
    }
  }
  listen(shadow, 'pointerup', endDrag, true);
  listen(shadow, 'pointercancel', endDrag, true);
  listen(window, 'blur', () => {
    gesture = null;
    pinch = null;
    fingers.clear();
    delete host.dataset.sliding;
  });

  listen(
    shadow,
    'wheel',
    (e) => {
      if (gesture || pinch) return;
      const at = timeSurface(e);
      if (!at) return;
      const zoom = e.ctrlKey || e.metaKey;
      const now = e.timeStamp;
      const modifier = zoom ? 'zoom' : e.shiftKey ? 'shift' : 'plain';
      if (wheelPlot !== at.name || now - wheelAt > 200 || wheelModifier !== modifier) {
        wheelModifier = modifier;
        wheelRemainder = 0;
        wheelAxis = e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY) ? 'x' : 'y';
      }
      wheelPlot = at.name;
      wheelAt = now;
      const sideways = wheelAxis === 'x';
      if (!at.overview && !sideways && !zoom) return;
      e.preventDefault();
      e.stopPropagation();
      const factor = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? at.width : 1;
      if (sideways && !zoom) {
        // A horizontal wheel always scrolls the data, even over the overview.
        const dx = e.shiftKey && !e.deltaX ? e.deltaY : e.deltaX;
        wheelRemainder += (dx * factor * (finish - start)) / (at.overview ? R - L : at.width);
        const move = Math.trunc(wheelRemainder / MIN) * MIN;
        wheelRemainder -= move;
        if (move) setWindow(start + move, finish + move, true);
        return;
      }
      const fraction = zoomFraction(pointOf(e, at), at);
      magnify(Math.exp(cap(e.deltaY * factor * (zoom ? 0.012 : 0.0035), -0.8, 0.8)), fraction, true);
    },
    { capture: true, passive: false },
  );

  function intervals(from, until, size, origin) {
    return Array.from({ length: Math.ceil((until - origin) / size) }, (_, i) => ({
      from: Math.max(from, origin + i * size),
      until: Math.min(until, origin + (i + 1) * size),
      running: 0,
    }));
  }
  // A work contributes only the time it ran inside each interval. The denominator
  // includes idle time, but excludes any part clipped by the window.
  function averageRunning(buckets, size, origin) {
    const from = buckets[0].from, until = buckets.at(-1).until;
    for (let j = 0; j < motion.length; j++) {
      const [t, active] = motion[j];
      if (t >= until) break;
      // default: Times are relative to capture. The last count holds until that instant.
      const next = motion[j + 1]?.[0] ?? 0;
      if (!active || next <= from) continue;
      for (let i = Math.max(0, Math.floor((t - origin) / size)); i < buckets.length && buckets[i].from < next; i++) {
        const b = buckets[i];
        b.running += active * (Math.min(next, b.until) - Math.max(t, b.from));
      }
    }
    for (const b of buckets) b.running /= b.until - b.from;
    return buckets;
  }
  function aggregate(from, until, size, origin = from) {
    const totals = intervals(from, until, size, origin).map((range) => ({
      ...range,
      merged: 0,
      lines: 0,
      added: 0,
      removed: 0,
      missing: 0,
      cost: 0,
      tokens: 0,
      input: 0,
      output: 0,
      unpriced: 0,
      uncounted: 0,
      by: new Map(),
    }));
    const pick = (t) => (t >= from && t < until ? totals[Math.floor((t - origin) / size)] : null);
    for (const [time, id] of allWork) {
      const b = pick(time);
      if (!b) continue;
      b.merged++;
      const diff = changes.get(id);
      if (!diff) b.missing++;
      else {
        b.added += diff.added;
        b.removed += diff.removed;
        b.lines += diff.added + diff.removed;
      }
    }
    for (const [t, w, c, input, , , unknown, output, uncounted] of funding) {
      const b = pick(t);
      if (!b) continue;
      b.cost += c;
      b.input += input;
      b.output += output;
      b.tokens += input + output;
      b.unpriced += unknown;
      b.uncounted += uncounted;
      // default: Each work starts at zero in a new interval.
      if (c > 0 || unknown) b.by.set(w, (b.by.get(w) || 0) + c);
    }
    return totals;
  }
  function reset(rebuild = true) {
    const span = finish - start;
    days = span / D;
    if (rebuild) {
      allWork = db.merges.filter((r) => passes(r[1]));
      funding = db.charges.filter((r) => passes(r[1]));
      motion = db.running.map((row) => [row[0], row[project < 0 ? 1 : project + 2]]);
    }
    begin = start;
    step = columnStep(span);
    bucketOrigin = clockStart(start, step);
    columns = span / step;
    slices = Math.ceil((finish - bucketOrigin) / step);
    sampleStep = step === H ? 5 * MIN : step >= 15 * MIN ? MIN : step === 5 * MIN ? 30000 : 5000;
    sampleOrigin = clockStart(start, sampleStep);
    bins = aggregate(start, finish, step, bucketOrigin);
    const hourStart = clockStart(start, H);
    hours = step === H ? bins : aggregate(start, finish, H, hourStart);
    const block = span <= D ? D : 7 * D,
      back = span <= D ? 7 : 4;
    const n = Math.min(back, Math.floor((finish - db.since) / block));
    const pastStart = finish - n * block;
    history = n ? averageRunning(aggregate(pastStart, finish, block), block, pastStart) : [];
    summaries = averageRunning(aggregate(start, finish, span), span, start)[0];
    averages = averageRunning(intervals(start, finish, sampleStep, sampleOrigin), sampleStep, sampleOrigin);
    $('totals').innerHTML =
      labels.markSvgViewBox +
      rect(1, 7, 3, 5) +
      rect(6, 1, 3, 11) +
      rect(11, 4, 3, 8) +
      '</svg>' +
      sliceName(step) +
      labels.totals;
    $('averages').innerHTML =
      labels.markSvgViewBox + path('M0 10H5V3H10V7H16', blue) + '</svg>' + sliceName(sampleStep) + labels.averages;
    hideGhost();
    highlight = -1;
    page = 0;
    chosenCause = null;
    agentPlotState = null;
    const last = bins.at(-1);
    const edge = timeMark < start ? bins[0] : last;
    setTimeMark(timeMark == null || timeMark < start || timeMark >= finish ? (edge.from + edge.until) / 2 : timeMark);
    $('work-compactions').selectPoint = null;
    filtered();
    draw();
  }
  function filtered() {
    const inside = (r) => r[0] >= begin && r[0] < finish;
    workRows = allWork.filter(inside);
    view = funding.filter(inside);
    selected = workRows.findIndex((row) => row[1] === workID);
    // default: Before the first selection show the last merge.
    if (selected < 0) selected = nearestWork(workMark ?? finish);
    if (selected >= 0) {
      workMark = workRows[selected][0];
      workID = workRows[selected][1];
    }
    missingCost = sum(view.map((r) => r[6]));
  }
  function draw() {
    W = width();
    if (!W) return;
    compact = window.innerWidth <= 680;
    narrow = W < 520;
    medium = !compact && W < 910;
    L = compact ? (narrow ? 136 : 198) : medium ? 213 : Math.min(287, Math.max(250, Math.round(W * 0.16) + 55));
    R = W - (narrow ? 13 : 42);
    $('by-work').style.setProperty('--rail', L + 'px');
    issuePlot = agentPlotState = null;
    $('work-compactions').selectPoint = null;
    timeline();
    activityChart();
    if (!$('ledger-panel').hidden) rankChart();
    monitor();
    plotAgents();
    for (const plot of workPlots) plot.draw();
    compactionPlot();
    placeGuides();
  }
  // A drag that returns to its starting point must not also select a value.
  listen(
    shadow,
    'click',
    (e) => {
      const origin = down;
      down = null;
      if (origin && e.detail && (origin.dragged || Math.hypot(origin.x - e.clientX, origin.y - e.clientY) > 4)) {
        e.preventDefault();
        e.stopPropagation();
      }
    },
    true,
  );
  // The window is shared. A time and a merged work are two independent selections.
  function nearestWork(t) {
    if (!workRows.length) return -1;
    let lo = 0,
      hi = workRows.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (workRows[mid][0] < t) lo = mid + 1;
      else hi = mid;
    }
    return lo > 0 && t - workRows[lo - 1][0] < workRows[lo][0] - t ? lo - 1 : lo;
  }
  function timeX(l, r, t = timeMark) {
    return l + ((r - l) * (t - start)) / (finish - start);
  }
  // Use the sample interval containing the pointer, including clipped edge intervals.
  // Rounding to the nearest tick would switch hourly totals before the hour ends.
  function sampleAt(t) {
    return cap(Math.floor((t - sampleOrigin) / sampleStep), 0, averages.length - 1);
  }
  function setTimeMark(t) {
    pinnedSample = sampleAt(t);
    timeMark = averages[pinnedSample].from;
    pinned = binAt(timeMark);
  }
  function selectTime(t) {
    const previous = pinned,
      previousSample = pinnedSample;
    setTimeMark(t);
    if (previousSample === pinnedSample) return;
    activityRead();
    if (issuePlot) markIssueTime(pinned, true);
    readAgent(pinned);
    if (previous !== pinned) {
      describeIssue(issueType);
      if (expanded('agent-works')) drawAgentDetail();
      if (!$('ledger-panel').hidden) rankRead();
      if (!$('alarm-list').hidden) $('causes')?.readTime?.();
      if (!$('engine-inspect').hidden) $('runtime')?.readTime?.(pinned);
    }
    placeGuides('time');
  }
  function selectWork(i) {
    if (!workRows[i] || selected === i) return;
    selected = i;
    workID = workRows[i][1];
    workMark = workRows[i][0];
    for (const plot of workPlots) plot.read();
    $('work-compactions').selectPoint?.(selected);
    placeGuides(labels.work);
  }
  function stepCursor(e, work) {
    if (!['ArrowRight', 'ArrowLeft'].includes(e.key) || e.target.closest('button,a')) return;
    e.preventDefault();
    hideGhost();
    const delta = e.key === 'ArrowRight' ? 1 : -1;
    if (work) selectWork(cap(selected + delta, 0, workRows.length - 1));
    else selectTime(averages[cap(pinnedSample + delta, 0, averages.length - 1)].from);
  }
  function guideGroup(svg) {
    return svg.closest('#by-work') ? labels.work : 'time';
  }
  function placeGuides(only) {
    if (!only || only === labels.work) {
      const m = workRows[selected];
      $('work-selection').innerHTML = m ? work(m[1]) + word(stamp(m[0]), 'mono') : '';
    }
    for (const axis of shadow.querySelectorAll('main .time-axis')) {
      const svg = axis.ownerSVGElement,
        group = guideGroup(svg);
      if (only && group !== only) continue;
      const t = group === 'work' ? workRows[selected]?.[0] : timeMark;
      let guide = svg.querySelector('.chart-guide');
      if (t == null) {
        guide?.remove();
        continue;
      }
      const left = +axis.dataset.left,
        width = +axis.dataset.width;
      if (!guide) {
        const y = +axis.dataset.y - 13;
        const label = group === 'work' ? labels.dragToSelectAMergedWork : labels.dragToSelectATime;
        svg.insertAdjacentHTML(
          'beforeend',
          labels.markGClassChartGuideDataGroup +
            group +
            '">' +
            labels.markLineClassGhostY1Y2 +
            y +
            '" visibility="hidden"/>' +
            labels.markLineClassSolidY1Y2 +
            y +
            '"/>' +
            labels.markPathClassGripMarkDMH5V5 +
            labels.markRectClassGripXYWidthHeight +
            y +
            '" fill="transparent"><title>' +
            label +
            '</title></rect></g></g>',
        );
        guide = svg.lastElementChild;
        // Keep the values above both lines, including when the pointer passes over a label.
        const values = svg.querySelector('.hoverline,#rank-cursor,#work-marker,#runtime-cursor');
        if (values) svg.append(values);
        svg.addEventListener('pointerleave', hideGhost);
      }
      const x = timeX(left, left + width, t);
      guide.querySelector('.fixed').setAttribute('transform', 'translate(' + x + ' 0)');
      guide.dataset.x = x;
      guide.dataset.left = left;
      guide.dataset.width = width;
    }
  }
  let ghostGroup = null;
  function hideGhost() {
    if (!ghostGroup) return;
    for (const line of shadow.querySelectorAll('.chart-guide .ghost')) line.setAttribute('visibility', 'hidden');
    ghostGroup = null;
  }
  function previewCursor(group, t) {
    if (ghostGroup !== group) hideGhost();
    ghostGroup = group;
    for (const guide of shadow.querySelectorAll('.chart-guide[data-group="' + group + '"]')) {
      const x = +guide.dataset.left + (guide.dataset.width * (t - start)) / (finish - start);
      const dashed = guide.querySelector('.ghost');
      dashed.setAttribute('x1', x);
      dashed.setAttribute('x2', x);
      dashed.setAttribute('visibility', Math.abs(x - guide.dataset.x) < 0.5 ? 'hidden' : 'visible');
    }
  }
  function pointTime(e, at) {
    return cap(start + pointOf(e, at) * (finish - start), start, finish - 1);
  }
  function inspectCursor(e, move) {
    if (gesture?.moved || pinch) return;
    const at = timeSurface(e);
    if (!at || at.overview || !at.group) {
      hideGhost();
      return;
    }
    const t = pointTime(e, at);
    if (at.group === 'time') {
      if (move) selectTime(t);
      else previewCursor('time', averages[sampleAt(t)].from);
    } else {
      // default: Plots without a direct hit snap to the nearest merge time.
      const i = at.svg.pickWork?.(e, move) ?? nearestWork(t);
      if (i < 0) return;
      if (move) selectWork(i);
      else previewCursor(labels.work, workRows[i][0]);
    }
  }
  listen(shadow, 'pointermove', (e) => {
    if (e.pointerType !== 'touch') inspectCursor(e, false);
  });
  listen(shadow, 'click', (e) => {
    hideGhost();
    inspectCursor(e, true);
  });
  listen(host, 'scroll', hideGhost, { passive: true });
  listen(window, 'blur', hideGhost);
  function timeAxis(l, r, y, a, b) {
    const dx = r - l,
      range = b - a,
      q = dx > 1000 ? 12 : dx > 680 ? 8 : dx > 495 ? 6 : dx > 300 ? 4 : 2;
    const fit =
      range === 7 * D || range === 28 * D
        ? dx >= 500
          ? 7
          : dx > 322
            ? 4
            : 2
        : range > D && range < 2 * D
          ? Math.min(q, Math.max(2, Math.floor(dx / 135)))
          : q;
    const html = clockTicks(a, b, dx, fit, (x, label, anchor, tx) => text(l + tx, y, label, anchor, 'axis'));
    return labels.markGClassTimeAxisDataLeft + l + '" data-width="' + dx + '" data-y="' + y + '">' + html + '</g>';
  }
  function strips(l, r, y, vs, peak, h, previous = false, title = null, buckets = bins) {
    const dx = (r - l) / (previous ? vs.length : buckets.length),
      pad = Math.min(dx * 0.2, previous ? 2 : 4);
    return vs
      .map((n, i) => {
        const height = n ? Math.max(1, (n / Math.max(1, peak)) * h) : 0;
        if (!n) return '';
        const width = previous ? dx : ((r - l) * (buckets[i].until - buckets[i].from)) / (finish - start),
          gap = Math.min(width * 0.2, pad);
        const bar = rect(
          (previous ? l + dx * i : timeX(l, r, buckets[i].from)) + gap / 2,
          y - height,
          width - gap,
          height,
          previous && i < vs.length - 1 ? axisCol : blue,
          previous && i < vs.length - 1 ? 0.42 : 0.83,
        );
        return title ? '<g><title>' + esc(title(n, i)) + '</title>' + bar + '</g>' : bar;
      })
      .join('');
  }
  function steps(vs, y, peak, h) {
    let result = '',
      d = '';
    const edge = (i) => L + (R - L) * cap((sampleOrigin + i * sampleStep - start) / (finish - start), 0, 1);
    for (let i = 0; i <= vs.length; i++) {
      const x = edge(i),
        // default: An extra zero closes the last step at the right edge.
        n = vs[i] || 0;
      if (n) {
        if (!d) d = 'M' + x + ',' + y;
        d += 'V' + (y - (n * h) / peak) + 'H' + edge(i + 1);
      } else if (d) {
        d += 'V' + y;
        result += path(d + 'Z', 'none', 0, '', blue, 0.12) + path(d, blue, 1.5);
        d = '';
      }
    }
    return result;
  }
  const count = (n) => n.toLocaleString('en-US');
  const diffText = (d) => '+' + count(d.added) + ' / −' + count(d.removed);
  function changedIn(b, compact) {
    if (b.missing && b.missing === b.merged) return '—';
    return (b.missing ? '≥' : '') + (compact ? short(b.lines) : count(b.lines));
  }
  function changeDetail(b) {
    if (b.missing === 0) return diffText(b);
    if (b.missing === b.merged) return labels.lineGap;
    return diffText(b) + ' · ' + b.missing + labels.unknownDiffs;
  }
  // A token count that adds some not all known is at least so many.
  const atLeast = (partial) => (partial ? '≥' : '');
  const tokenText = (input, output, partial) =>
    atLeast(partial) + short(input) + labels.tokenInput + ' / ' + atLeast(partial) + short(output) + labels.tokenOutput;
  const tokenTotal = (b) => atLeast(b.uncounted) + short(b.tokens);
  const runningText = (v) => (v > 0 && v < 0.05 ? '<0.1' : v.toFixed(1));
  const costText = (b, digits) => (b.unpriced ? '≥' : '') + dollars(b.cost, digits);
  function activityChart() {
    const svg = $('activity').querySelector('svg'),
      a = narrow ? 76 : L - (compact || medium ? 73 : 102),
      b = L - (narrow ? 9 : 18);
    const rows = [
      { name: labels.mergedPRs, key: 'merged', buckets: bins, show: (b) => String(b.merged) },
      { name: labels.hourlyLines, key: 'lines', buckets: hours, show: changedIn },
      { name: labels.cost, key: 'cost', buckets: bins, show: (b, compact) => costText(b, compact ? 0 : 2) },
      { name: labels.hourlyTokens, key: 'tokens', buckets: hours, show: tokenTotal },
      { name: labels.avgRunning, key: 'running', buckets: averages, show: (b) => runningText(b.running) },
    ];
    const sy = compact ? 42 : 35,
      top = 18,
      h = sy * rows.length + top;
    historyBox = { sy, top, rows };
    let s = text(0, 11, compact ? labels.windowLabel : spanName(finish - start).toUpperCase());
    s += text(
      (a + b) / 2,
      11,
      !history.length ? '—' : history.length + (days <= 1 ? labels.days : labels.wks),
      'middle',
    );
    s += line((L + b) / 2, 0, (L + b) / 2, h - 3);
    for (const [index, row] of rows.entries()) {
      const { name, key, buckets, show } = row;
      const y = top + sy * (index + 1) - 3,
        vals = buckets.map((b) => b[key]),
        p = Math.max(...vals),
        v = history.map((b) => b[key]);
      const total = show(summaries, true);
      const isAverage = key === 'running';
      row.level = (v) => y - ((isAverage ? sy - 9 : sy - 15) * v) / Math.max(1, p);
      if (compact) s += text(0, y - 22, name) + text(0, y - 5, total, 'start', 'amount');
      else s += text(0, y - 11, name, 'start', 'label') + text(a - 10, y - 11, total, 'end', 'amount');
      s += line(a, y, b, y) + line(L, y, R, y);
      s += strips(a, b, y, v, Math.max(...v), sy - 12, true);
      if (!isAverage) {
        s += strips(L, R, y, vals, p, sy - 15, false, null, buckets);
        if (key === 'lines') {
          for (const bucket of buckets) {
            if (!bucket.missing) continue;
            const left = timeX(L, R, bucket.from),
              right = timeX(L, R, bucket.until);
            s +=
              '<g><title>' +
              esc(changeDetail(bucket)) +
              '</title>' +
              line(left, y, right, y, axisCol, 2, 1, '2 2') +
              '</g>';
          }
        }
        if (p && !narrow) {
          const k = vals.indexOf(p),
            pos = timeX(L, R, (buckets[k].from + buckets[k].until) / 2);
          s += text(cap(pos, L + 13, R - 14), y - sy + 11, show(buckets[k], true), 'middle', 'axis', ink);
        }
      } else if (p > 0) s += steps(vals, y, Math.max(1, p), sy - 9);
    }
    s += timeAxis(L, R, h + 12, start, finish);
    s += labels.markGIdActivityCursorClassHoverlineG;
    history.forEach((past, i) => {
      const w = (b - a) / history.length;
      const title =
        stamp(past.from) +
        ' – ' +
        stamp(past.until) +
        ' · ' +
        past.merged +
        labels.merged +
        ' · ' +
        runningText(past.running) +
        labels.runningAverage +
        ' · ' +
        costText(past) +
        ' · ' +
        changedIn(past, true) +
        labels.lines +
        ' · ' +
        tokenTotal(past) +
        labels.tokensUsed;
      s += '<g><title>' + esc(title) + '</title>' + rect(a + i * w, top, w, h - top, 'transparent') + '</g>';
    });
    s += labels.markRectIdZoneFillTransparentX + L + '" width="' + (R - L) + '" height="' + h + '"/>';
    svg.setAttribute('height', h + 16);
    svg.innerHTML = s;
    activityRead();
  }
  function activityRead() {
    const b = bins[pinned],
      p = averages[pinnedSample],
      { sy, top } = historyBox;
    const x = timeX(L, R);
    const hour = hours[cap(Math.floor((timeMark - clockStart(start, H)) / H), 0, hours.length - 1)];
    $('time-selection').textContent = sampleStep < MIN ? md(timeMark) + ' ' + hms(timeMark) : stamp(timeMark);
    $('activity-cursor').innerHTML = historyBox.rows
      .map(({ buckets, key, show, level }, index) => {
        const point = buckets === averages ? p : buckets === hours ? hour : b;
        return pointTags(
          x,
          [{ j: 0, n: show(point, false), y: level(point[key]) }],
          R,
          top + sy * index + 8,
          top + sy * (index + 1) - 8,
          C,
          L,
        );
      })
      .join('');
    let desc =
      word(binLabel(pinned), 'num') +
      word(b.merged + labels.merged) +
      word(costText(b), 'num') +
      (step === H ? '' : word(interval(hour.from, hour.until), 'num')) +
      word(changeDetail(hour), 'num') +
      word(
        atLeast(hour.uncounted) +
          count(hour.tokens) +
          labels.tokensUsed +
          ' · ' +
          tokenText(hour.input, hour.output, hour.uncounted),
        'num',
      ) +
      word(interval(p.from, p.until), 'num') +
      word(runningText(p.running) + labels.runningAverage);
    if (b.by.size) {
      const high = [...b.by.entries()].sort((a, b) => b[1] - a[1])[0];
      desc += word(labels.highestCost) + work(high[0]);
    }
    $('activity-read').innerHTML = desc;
  }
  $('activity').onkeydown = (e) => stepCursor(e, false);

  // The plots share the time scale. Each measure has its own vertical scale.
  const delivery = {
    key: labels.deliveryTime,
    field: 16,
    unit: 'time',
    color: C[4],
    dash: '2 3',
    explain: labels.firstRoundToMergeExcludingPausesAndEngine,
  };
  const agentTime = {
    key: labels.agentTime,
    field: 17,
    unit: 'time',
    color: C[5],
    explain: labels.timeWithAnAgentRunningBeforeMergeConcurrent,
  };
  const fastChecks = { key: labels.fastChecks, field: 4, unit: 'time', explain: labels.fastChecksTitle };
  const linesChanged = { key: labels.linesChanged, unit: 'count', color: C[0], explain: labels.linesDescription };
  const workMetrics = [
    linesChanged,
    {
      key: labels.cost,
      field: 9,
      unit: 'money',
      color: C[3],
      dash: '5 3',
      explain: labels.workCostThroughTheLatestReading,
    },
    { key: labels.rounds, field: 13, unit: 'count', color: C[2], explain: labels.recordedAgentRoundsInThisWork },
    delivery,
    agentTime,
  ];
  const checks = [
    { key: labels.queue, field: 3, unit: 'time', explain: labels.totalTimeWaitingForAMergeTurn },
    fastChecks,
    { key: labels.fullChecks, field: 8, unit: 'time', explain: labels.fullChecksTitle },
  ];
  function valueOf(row, spec) {
    if (spec !== linesChanged) return row[spec.field];
    const diff = changes.get(row[1]);
    return diff ? diff.added + diff.removed : null;
  }
  const format = (v, unit) =>
    v == null ? '—' : unit === 'time' ? duration(v) : unit === 'money' ? dollars(v) : short(v);
  function lineAxis(
    left,
    right,
    top,
    bottom,
    seriesColor,
    peak,
    normal = (v) => v / Math.max(1, peak),
    label = String,
  ) {
    if (!seriesColor || peak == null)
      return (
        line(left, bottom, right, bottom) +
        line(left, top, right, top, grid, 1, 1, '3 4') +
        line(left, (top + bottom) / 2, right, (top + bottom) / 2, grid, 1, 1, '3 4')
      );
    const color = labels.colorMixInSrgb + seriesColor + ' 68%,var(--text))';
    const unit = 10 ** Math.max(0, Math.floor(Math.log10(Math.max(1, peak / 5))));
    const every = unit * [1, 2, 5, 10].find((n) => n * unit >= peak / 5);
    const ticks = [0],
      yAt = (n) => bottom - normal(n) * (bottom - top);
    for (let n = every; n < peak; n += every) {
      if (yAt(n) - top >= 17 && yAt(ticks.at(-1)) - yAt(n) >= 17) ticks.push(n);
    }
    if (peak) ticks.push(peak);
    return (
      line(left, top, left, bottom, color, 1, 0.4) +
      ticks
        .map((n) => {
          const y = yAt(n);
          return (
            line(left - 4, y, left, y, color) +
            line(left, y, right, y, grid, 1, 1, n ? '3 4' : '') +
            text(left - 7, y + 3.5, label(n), 'end', 'axis', color)
          );
        })
        .join('')
    );
  }
  // Keep the outgoing scale while it fades. A redraw starts with a fresh axis.
  function showScale(id, k, draw) {
    const axis = $(id),
      key = String(k);
    const previous = axis.querySelector('[aria-hidden="false"]');
    if (previous?.dataset.scale === key) return;
    previous?.setAttribute('aria-hidden', 'true');
    const next = axis.querySelector('[data-scale="' + key + '"]');
    if (next) next.setAttribute('aria-hidden', 'false');
    else
      axis.insertAdjacentHTML(
        'beforeend',
        labels.markGClassAxisLayerDataScale + key + '" aria-hidden="false">' + draw() + '</g>',
      );
  }
  function highlightSeries(button, layer, active, k) {
    button.classList.toggle('focused', active === k);
    layer.classList.toggle('faint', active >= 0 && active !== k);
    layer.classList.toggle('focus', active === k);
  }
  const axisNumber = new Intl.NumberFormat('en-US', {
    notation: 'compact',
    maximumSignificantDigits: 3,
    useGrouping: false,
  });
  function measureScale(spec) {
    const { unit } = spec;
    const vals = workRows
      .flatMap((row) => (spec === fastChecks ? [row[4], row[6]] : [valueOf(row, spec)]))
      .filter((v) => v != null);
    if (!vals.length) return null;
    const max = Math.max(...vals),
      time = unit === 'time',
      money = unit === 'money';
    const curved = time && max > 15 * MIN;
    const step = time ? (max >= H ? H : max >= 4 * MIN ? MIN : 1000) : money ? (max >= 10000000 ? 1000000 : 10000) : 1;
    const peak = Math.ceil(max / step);
    const normal = (v) => (curved ? Math.sqrt(v / Math.max(1, peak)) : v / Math.max(1, peak));
    const label = (v) =>
      time
        ? short(v) + (step === H ? 'h' : step === MIN ? 'm' : 's')
        : money
          ? step === 10000
            ? dollars(v * step)
            : '$' + axisNumber.format(v)
          : axisNumber.format(v);
    return { peak, normal, label, curved, position: (v) => normal(v / step) };
  }
  // Give each plot its own highlight, scales and geometry. Both select the
  // same work, even if more than one merge has the very same timestamp.
  function workPlot(id, cycle) {
    const ciPlot = cycle === checks;
    const part = (name) => $(id + '-' + name);
    const svg = part('plot'),
      legend = part('legend');
    const ks = cycle.map((s, k) => k);
    let geometry = null,
      solo = -1,
      hot = -1;
    // default: lines without a dash pattern are solid.
    const mergeDash = (k) => cycle[k].dash || '';
    function drawPlot() {
      hot = -1;
      const n = workRows.length;
      const incomplete = workRows.filter((r) => cycle.some((spec) => valueOf(r, spec) == null)).length;
      let note = ciPlot
        ? labels.fastChecksRange
        : n + ' ' + (n === 1 ? 'merge' : labels.merges) + labels.deliveryExcludesPauses;
      if (incomplete) note += ' · ' + incomplete + labels.withGaps;
      part('note').textContent = note + labels.independentScales;
      if (!n) {
        legend.hidden = true;
        svg.setAttribute('height', 87);
        svg.innerHTML =
          text(W / 2, 38, labels.noEngineMergesInThisInterval, 'middle', 'strong') +
          line(L, 65, R, 65) +
          timeAxis(L, R, 80, begin, finish);
        part('read').textContent = !ciPlot && view.length ? labels.seeUsageByWorkInActivityForCharges : '';
        part('guide').textContent = '';
        geometry = null;
        return;
      }
      const l = L,
        r = R,
        top = 10,
        baseline = 115 + 32 * (cycle.length - 4);
      // default: A series without its own colour takes its position in the palette.
      const colors = cycle.map((s, k) => s.color ?? C[k]);
      const scales = cycle.map(measureScale);
      const X = (t) => l + ((r - l) * (t - begin)) / (finish - begin);
      // default: An empty series has no height and draws no point.
      const Y = (v, k) => baseline - (scales[k]?.position(v) || 0) * (baseline - top);
      const coords = workRows.map((row) =>
        cycle.map((spec, k) => {
          const value = valueOf(row, spec);
          return value == null ? null : [X(row[0]), Y(value, k)];
        }),
      );
      geometry = { l, r, top, baseline, X, Y, coords, ks, scales, colors, focus: null };
      part('guide').textContent = [scales.some((s) => s?.curved) && labels.longTimesOnSquareRootScales]
        .filter(Boolean)
        .join(' · ');
      legend.hidden = false;
      legend.innerHTML = cycle
        .map(
          ({ key, explain }, k) =>
            labels.markButtonTypeButtonStyleSeries +
            colors[k] +
            '" aria-pressed="' +
            (solo === k) +
            '" title="' +
            esc(explain) +
            labels.selectToKeepThisScale +
            labels.markSvgViewBoxAriaHiddenTrue +
            line(0, 6, 16, 6, colors[k], 1.6, 1, mergeDash(k)) +
            pointSymbol(k, 8, 6, 3.4, colors) +
            '</svg>' +
            word(key) +
            '<b></b></button>',
        )
        .join('');
      [...legend.children].forEach((el, k) => {
        el.onpointerenter = el.onfocus = () => {
          hot = k;
          mergeRead();
        };
        el.onpointerleave = el.onblur = () => {
          hot = -1;
          mergeRead();
        };
        el.onclick = () => {
          hot = -1;
          solo = solo === k ? -1 : k;
          mergeRead();
        };
      });
      let out = '<g id="' + id + '-axis"></g>';
      if (!scales.some(Boolean)) out += text((l + r) / 2, baseline / 2, labels.noValuesRecorded, 'middle');
      const dense = n > (r - l) / 4;
      for (const k of ks) {
        let d = '',
          dots = '',
          range = '';
        for (let i = 0; i < n; i++) {
          const co = coords[i][k],
            m = workRows[i];
          if (!co) continue;
          const [x, y] = co;
          if (cycle[k] === fastChecks && m[7] > 1) {
            const a = Y(m[5], k),
              b = Y(m[6], k);
            range += line(x, a, x, b, colors[k], 1, 0.4);
            if (!dense)
              range += line(x - 2, a, x + 2, a, colors[k], 1, 0.5) + line(x - 2, b, x + 2, b, colors[k], 1, 0.5);
          }
          const prior = coords[i - 1]?.[k],
            next = coords[i + 1]?.[k];
          d += (prior ? 'L' : 'M') + x + ',' + y;
          const near = (prior && x - prior[0] < 7) || (next && next[0] - x < 7);
          dots += dense || near ? circle(x, y, dense ? 1.15 : 1.7, colors[k]) : pointSymbol(k, x, y, 2.35, colors);
        }
        out +=
          labels.markGClassSeriesIdLayer +
          id +
          '-layer-' +
          k +
          '">' +
          range +
          labels.markPathClassCurveD +
          d +
          '" stroke="' +
          colors[k] +
          '" stroke-width="' +
          (dense ? 1.05 : 1.6) +
          labels.markStrokeLinecapRoundStrokeLinejoinRoundStrokeDasharray +
          mergeDash(k) +
          '" fill="none"/>' +
          dots +
          '</g>';
      }
      const bottom = baseline;
      out +=
        timeAxis(l, r, bottom + 16, begin, finish) +
        '<g id="' +
        id +
        '-inspect' +
        labels.markInspect +
        l +
        '" y="0" width="' +
        (r - l) +
        '" height="' +
        bottom +
        '"/>';
      svg.setAttribute('height', bottom + 21);
      svg.innerHTML = out;
      mergeRead();
    }
    function mergeRead() {
      if (!geometry || !workRows.length) return;
      const m = workRows[selected],
        { l, r, top, baseline, coords, X, scales, colors } = geometry;
      if (!m) return;
      const x = X(m[0]),
        active = hot >= 0 ? hot : solo;
      let s = '';
      if (geometry.focus !== active) {
        const scale = scales[active];
        showScale(id + '-axis', active, () =>
          lineAxis(l, r, top, baseline, colors[active], scale?.peak, scale?.normal, scale?.label),
        );
        geometry.focus = active;
      }
      const tags = [];
      cycle.forEach((spec, k) => {
        const val = valueOf(m, spec),
          value = (spec.field === 9 && m[14] ? '≥' : '') + format(val, spec.unit);
        const el = legend.children[k];
        el.querySelector('b').textContent = spec === linesChanged && val != null ? count(val) : value;
        if (spec === delivery || spec === agentTime) {
          const detail =
            val == null
              ? labels.timingIncomplete
              : spec === delivery
                ? duration(m[15]) + labels.elapsed + duration(m[15] - val) + labels.excluded
                : labels.excludesSeparateToolCallsAndCIWaits;
          el.title = spec.explain + '. ' + detail + labels.selectToKeepThisScale2;
        }
        el.setAttribute('aria-pressed', String(solo === k));
        highlightSeries(el, part('layer-' + k), active, k);
        const v = coords[selected][k];
        if (v && (solo < 0 || solo === k)) tags.push({ j: k, y: v[1], n: value });
      });
      s += pointTags(x, tags, r, top, baseline, colors, l);
      part('inspect').innerHTML = s;
    }
    function readDetails() {
      const m = workRows[selected];
      if (!m) return;
      const id = m[1],
        proj = projectOf(id),
        num = m[2];
      const pr =
        num && db.repositories[id]
          ? jump(db.repositories[id] + '/pull/' + num, 'PR' + num)
          : num
            ? word('PR' + num, 'num')
            : '';
      const ref = work(id) + word(proj) + pr + word(stamp(m[0]), 'num');
      if (ciPlot) {
        const ci = m[7]
          ? m[7] +
            (m[7] === 1 ? labels.fastCheckCount : labels.fastChecksCount) +
            (m[7] === 1 ? '' : ' · ' + duration(m[5]) + '–' + duration(m[6]))
          : labels.noFastCheckTime;
        part('read').innerHTML = ref + word(ci) + (m[8] == null ? word(labels.noFullCheckTime) : '');
        return;
      }
      const periodCharges = view.filter((v) => v[1] === id);
      const charged = sum(periodCharges.map((v) => v[2]));
      const known = periodCharges.every((v) => !v[6]);
      const diff = changes.get(id);
      part('read').innerHTML =
        ref +
        word(diff ? count(diff.added + diff.removed) + labels.lines + ' · ' + diffText(diff) : labels.lineGap, 'num') +
        word((m[14] ? '≥' : '') + dollars(m[9]) + labels.lifetime, 'num') +
        table(
          labels.costDetails,
          labels.tokensUsed.trim(),
          atLeast(m[18]) + count(m[10]) + labels.tokenInput + ' / ' + atLeast(m[18]) + count(m[11]) + labels.tokenOutput,
        ) +
        word((known ? '' : '≥') + dollars(charged) + labels.inView);
    }
    function hitWork(e) {
      if (!geometry) return null;
      const { l, r, coords, ks } = geometry,
        bb = svg.getBoundingClientRect();
      const x = e.clientX - bb.left,
        y = e.clientY - bb.top;
      if (x < l || x > r) return null;
      const nearest = nearestWork(begin + ((x - l) * (finish - begin)) / (r - l));
      let best = 9,
        which = nearest,
        near = -1;
      coords.forEach((set, i) => {
        if (Math.abs(geometry.X(workRows[i][0]) - x) > best) return;
        for (const j of ks) {
          if ((solo >= 0 && solo !== j) || !set[j]) continue;
          const distance = Math.hypot(set[j][0] - x, set[j][1] - y);
          if (distance < best) {
            best = distance;
            which = i;
            near = j;
          }
        }
      });
      return { which, near };
    }
    svg.pickWork = (e, move) => {
      const hit = hitWork(e);
      // default: No hit leaves all lines in view.
      const near = !move && solo < 0 ? (hit?.near ?? -1) : -1;
      if (hot !== near) {
        hot = near;
        mergeRead();
      }
      return hit?.which;
    };
    svg.onpointerleave = () => {
      if (hot >= 0) {
        hot = -1;
        mergeRead();
      }
    };
    $(id).onkeydown = (e) => stepCursor(e, true);
    return {
      draw() {
        drawPlot();
        readDetails();
      },
      read() {
        mergeRead();
        readDetails();
      },
      clear() {
        solo = hot = -1;
        mergeRead();
      },
    };
  }
  const workPlots = [workPlot('merge', workMetrics), workPlot('ci', checks)];

  // A work has one row, even when many others charge at the same time.
  const amount = (n, exact = false) => (usage === 0 ? dollars(n, exact ? 2 : 0) : usage === 1 ? short(n) : String(n));
  // Where no column of the measure shown has a figure: none is priced, or its tokens are not known.
  const noPeak = () => (usage === 0 ? labels.unpriced : labels.unknown);
  function rankChart() {
    const svg = $('ranks').querySelector('svg'),
      groups = new Map(),
      key = usage + 2;
    const mergedIDs = new Set(allWork.filter((r) => r[0] >= start && r[0] < finish).map((r) => r[1]));
    const missing = missingCost && usage === 0;
    // What of a row is not all known in the measure shown: its cost, or its input tokens.
    const partialOf = (e) => (usage === 0 ? e[6] : usage === 1 ? e[8] : 0);
    const caption = sliceName(step),
      number = slices;
    const ledgerColumns = Array.from({ length: number }, () => ({ n: 0, total: 0, partial: 0 }));
    rankScale = null;
    for (const e of view) {
      const id = e[1];
      if (!groups.has(id))
        groups.set(id, {
          id,
          total: 0,
          rounds: 0,
          partial: 0,
          slots: new Map(),
          high: 0,
          peak: -1,
          merged: mergedIDs.has(id),
        });
      const g = groups.get(id);
      g.rounds += e[5];
      g.partial += partialOf(e);
      const value = e[key],
        idx = binAt(e[0]),
        partial = partialOf(e) > 0;
      if (!value && !partial) continue;
      if (!g.slots.has(idx)) {
        g.slots.set(idx, { total: 0, n: 0, missing: 0 });
        ledgerColumns[idx].n++;
      }
      const bucket = g.slots.get(idx);
      bucket.total += value;
      bucket.n++;
      bucket.missing += Number(partial);
      ledgerColumns[idx].total += value;
      ledgerColumns[idx].partial += Number(partial);
      g.total += value;
      if (bucket.total > g.high) {
        g.high = bucket.total;
        g.peak = idx;
      }
    }
    ranked = Array.from(groups.values())
      .filter((o) => o.total > 0 || o.partial)
      .sort((a, b) => b.total - a.total);
    const total = sum(ranked.map((g) => g.total)),
      other = ranked.filter((g) => !g.merged),
      outside = sum(other.map((g) => g.total)),
      fraction = total ? outside / total : 0;
    // default: A list without positive charges needs a nonzero divisor and draws no bars.
    const max = ranked[0]?.total || 1;
    page = cap(page, 0, Math.max(0, Math.ceil(ranked.length / countRows) - 1));
    const chunk = ranked.slice(page * countRows, (page + 1) * countRows);
    const topN = Math.min(5, ranked.length);
    const share = total ? Math.round((sum(ranked.slice(0, topN).map((g) => g.total)) / total) * 100) : 0;
    $('cost-note').textContent =
      atLeast(view.some((e) => partialOf(e) > 0)) +
      amount(total, usage === 0) +
      labels.recorded +
      ranked.length +
      labels.works +
      (topN && topN < ranked.length ? labels.top + topN + labels.accountFor + share + '%' : '');
    $('share').innerHTML = ranked.length
      ? labels.markIStyleWidth +
        fraction * 100 +
        '%"></i></span>' +
        word(
          Math.round(fraction * 100) +
            labels.ofRecorded +
            [labels.cost2, labels.uncachedInput2, labels.compactions3][usage] +
            labels.from +
            other.length +
            labels.works,
        ) +
        word(labels.withoutAMergeInThisWindow) +
        (missing ? word(missingCost + labels.unpricedRecords) : '')
      : '';
    $('pages').hidden = ranked.length <= countRows;
    $('range').textContent = page * countRows + 1 + '–' + (page * countRows + chunk.length) + labels.of + ranked.length;
    $('prev').disabled = page === 0;
    $('next').disabled = (page + 1) * countRows >= ranked.length;
    if (!chunk.length) {
      svg.setAttribute('height', 70);
      svg.innerHTML =
        text(
          W / 2,
          38,
          labels.no +
            [labels.charges, labels.uncachedInput2, labels.compactions3][usage] +
            labels.recordedInThisInterval,
          'middle',
          'strong',
        ) + timeAxis(L, R, 65, start, finish);
      $('rank-read').textContent = '';
      ranking = -1;
      return;
    }
    const row = 25,
      top = 20,
      hh = row * chunk.length + top,
      l = L,
      r = R,
      over = compact ? l - 9 : l - 16;
    const maxColumn = Math.max(...chunk.map((g) => g.high)),
      dx = (r - l) / columns;
    const barWidth = dx - Math.min(dx * 0.2, 4),
      height = (v) => (maxColumn ? Math.sqrt(v / maxColumn) * (row - 6) : 0);
    rankScale = { row, top, hh, l, r, caption, dx, columns: ledgerColumns, height, barWidth };
    const measure = [labels.cost, labels.input, labels.compactions][usage];
    const label = narrow ? caption : (measure + labels.per + caption + labels.sharedSquareRootScale).toUpperCase();
    let out =
      text(0, 12, labels.work2) +
      text(over, 12, labels.total, 'end') +
      text(l, 12, label) +
      text(
        r,
        12,
        maxColumn
          ? (narrow ? '' : labels.peak) + atLeast(chunk.some((g) => g.partial)) + showValue(maxColumn)
          : noPeak(),
        'end',
        'axis',
      );
    for (let i = 1; i < 12; i++) {
      if (i % 2 && r - l < 580) continue;
      const x = l + ((r - l) * i) / 12;
      out += line(x, top, x, hh, grid, 1, 0.7, '2 3');
    }
    chunk.forEach((g, i) => {
      const y = top + (i + 1) * row - 3;
      out +=
        '<g id="rank-' +
        g.id +
        '">' +
        rect(0, y - row + 2, W, row, blue, 0) +
        labels.markATargetBlankRelNoopenerHrefWorks +
        g.id +
        '">' +
        text(0, y - 6, 'W' + g.id, 'start', 'wref') +
        '</a>';
      if (!compact && g.total > 0) out += rect(55, y - 13, Math.max(1, ((over - 130) * g.total) / max), 7, blue, 0.65);
      out += text(over, y - 6, atLeast(g.partial) + showValue(g.total), 'end', 'val');
      out += line(l, y + 0.5, r, y + 0.5, grid, 1, 0.82);
      for (const [index, b] of g.slots) {
        const x = l + binCenter(index) * dx,
          h = height(b.total),
          w = barWidth * binWidth(index);
        if (h > 0) out += rect(x - w / 2, y - Math.max(1.3, h), w, Math.max(1.3, h), blue, 0.9);
        if (b.missing) out += line(x - w / 2, y - row + 7, x + w / 2, y - row + 7, 'var(--orange)', 2);
      }
      out += '</g>';
    });
    out += timeAxis(l, r, hh + 13, begin, finish) + '<g id="rank-cursor"></g>';
    svg.innerHTML = out;
    svg.setAttribute('height', hh + 17);
    ranking = cap(ranking, 0, chunk.length - 1);
    rankRead();
    placeGuides('time');
  }
  function linkWork(id) {
    if (!rankScale || $('ledger-panel').hidden) return;
    for (const g of ranked.slice(page * countRows, (page + 1) * countRows)) {
      const el = $('rank-' + g.id);
      if (el) el.firstElementChild.setAttribute('opacity', g.id === id ? 0.09 : 0);
    }
  }
  function rankRead(t) {
    const g = ranked[page * countRows + ranking];
    if (!g || !rankScale || !$('rank-cursor')) return;
    if (t == null) t = timeMark;
    const { row, top, hh, l, r, caption, dx, columns, height, barWidth } = rankScale;
    const label = (i, full = false) => {
      const t = bins[i].from;
      return full ? binLabel(i) : (finish - begin > D ? md(t) + ' ' : '') + hm(t);
    };
    let info =
      work(g.id) +
      word(projectOf(g.id)) +
      word(atLeast(g.partial) + showValue(g.total) + labels.total2, 'num');
    let cursor = '';
    if (t != null) {
      const i = binAt(t),
        v = g.slots.get(i),
        col = columns[i];
      const x = l + binCenter(i) * dx,
        y = top + (ranking + 1) * row - 3,
        w = barWidth * binWidth(i);
      cursor = '';
      if (v && v.total) {
        const h = height(v.total);
        cursor += rect(x - w / 2, y - h, w, h, 'var(--dark-measure)') + circle(x, y - h, 2.25, 'var(--dark-measure)');
      } else cursor += line(x, y - row + 5, x, y, ink, 1, 0.52);
      const value = v ? (v.missing ? '≥' : '') + showValue(v.total) : labels.noEntry;
      if (v) cursor += pointTags(x, [{ j: 0, y: y - height(v.total), n: value }], r, y - row + 10, y - 5, C, l);
      info += word(label(i, true), 'num') + word(value, 'num');
      if (v) info += word(v.n + (v.n === 1 ? labels.entry : labels.entries));
      info += word(
        col.n
          ? col.n +
              (col.n === 1 ? labels.work3 : labels.works) +
              labels.inThisInterval +
              atLeast(col.partial) +
              showValue(col.total)
          : labels.noUsageInThisInterval,
        'small-hide',
      );
    } else {
      const peak =
        g.peak < 0
          ? noPeak()
          : labels.peak + caption + ' · ' + atLeast(g.partial) + showValue(g.high) + labels.at + label(g.peak);
      info +=
        word(g.rounds + labels.rounds2) + word(g.merged ? labels.mergedInPeriod : labels.noMergeInPeriod) + word(peak);
    }
    $('rank-cursor').innerHTML = cursor;
    $('rank-read').innerHTML = info;
    linkWork(g.id);
  }
  $('ranks').onclick = (e) => {
    if (!ranked.length || !rankScale) return;
    const { row, top, hh } = rankScale,
      y = e.clientY - $('ranks').getBoundingClientRect().top;
    if (y < top || y > hh) return;
    ranking = cap(Math.floor((y - top) / row), 0, Math.min(countRows, ranked.length - page * countRows) - 1);
    rankRead();
  };
  $('ranks').onkeydown = (e) => {
    stepCursor(e, false);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      ranking = cap(
        ranking + (e.key === 'ArrowDown' ? 1 : -1),
        0,
        Math.min(countRows, ranked.length - page * countRows) - 1,
      );
      rankRead();
    }
  };
  listen(shadow, 'keydown', (e) => {
    if (e.key !== 'Escape' || e.target.tagName === 'SELECT') return;
    hideGhost();
    if (expanded('agent-works')) toggleAgentWorks(false);
    for (const plot of workPlots) plot.clear();
  });
  const installed = '/#/';
  function jump(url, label, title = labels.openInANewTab) {
    return '<a href="' + esc(url) + '" title="' + esc(title) + labels.markTargetBlankRelNoopener + esc(label) + '</a>';
  }
  function runjump(w, n, r) {
    return jump(
      installed + 'works/' + w + '/runs/' + n + (r ? '/rounds/' + r : ''),
      labels.run + n + (r ? ' · ' + r : ''),
      labels.openW + w + ', run ' + n + (r ? ', round ' + r : ''),
    );
  }
  // Measure the whole detail area, including its spacing. Keep the chart above it still.
  const inFlight = new WeakMap(),
    reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
  // Only discrete switches replace a plot with a fade. Dragging and scrolling stay direct.
  function reveal(element) {
    if (reducedMotion.matches || !element?.animate) return;
    const style = getComputedStyle(element);
    element.animate([{ opacity: 0.6 }, { opacity: 1 }], {
      duration: parseFloat(style.getPropertyValue('--slide-time')),
      easing: 'ease-out',
    });
  }
  function switchPlot(id, draw) {
    const plot = $(id);
    fold(plot, true, draw);
    reveal(plot);
  }
  function revealPlots() {
    for (const plot of shadow.querySelectorAll('.chart-group:not(#machines) .graph>svg')) reveal(plot);
  }
  function fold(panel, on, draw) {
    const native = panel instanceof HTMLDetailsElement;
    const frame = native ? panel.lastElementChild : panel.parentElement;
    const prior = inFlight.get(frame);
    if (!on && !prior && (native ? !panel.open : panel.hidden)) return;
    // Browsers can measure the contents of a closed details element at full height.
    const from = native && !panel.open ? 0 : frame.getBoundingClientRect().height;
    const opacity = from ? Number(getComputedStyle(frame).opacity) : 0;
    prior?.cancel();
    inFlight.delete(frame);
    frame.inert = !on;
    if (on) {
      if (native) panel.open = true;
      else panel.hidden = false;
      draw?.();
    }
    const to = on ? frame.getBoundingClientRect().height : 0;
    function finish() {
      if (!on) {
        if (native) panel.open = false;
        else panel.hidden = true;
      }
      inFlight.delete(frame);
    }
    if (reducedMotion.matches || Math.abs(from - to) < 1 || !frame.animate) {
      finish();
      return;
    }
    const style = getComputedStyle(frame);
    const motion = frame.animate(
      [
        { height: from + 'px', opacity, overflow: 'hidden' },
        { height: to + 'px', opacity: on ? 1 : 0, overflow: 'hidden' },
      ],
      {
        duration: parseFloat(style.getPropertyValue('--turn-time')),
        easing: style.getPropertyValue('--turn-ease').trim(),
        fill: 'both',
      },
    );
    inFlight.set(frame, motion);
    motion.onfinish = () => {
      if (inFlight.get(frame) !== motion) return;
      finish();
      motion.cancel();
    };
  }
  listen(shadow, 'click', (e) => {
    const summary = e.target.closest('summary');
    if (!summary || e.defaultPrevented) return;
    e.preventDefault();
    const details = summary.parentElement;
    fold(details, !details.open || details.lastElementChild.inert);
  });
  function expanded(id) {
    return $(id).getAttribute('aria-expanded') === 'true';
  }
  function expand(id, on, draw) {
    const button = $(id);
    button.setAttribute('aria-expanded', String(on));
    fold($(button.getAttribute('aria-controls')), on, draw);
  }
  function ledger(on) {
    $('show-ledger').title = on ? labels.hideUsageByWork : labels.showUsageByWorkBelowActivity;
    expand('show-ledger', on, rankChart);
  }
  $('show-ledger').onclick = () => ledger(!expanded('show-ledger'));
  $('show-engine').onclick = () => expand('show-engine', !expanded('show-engine'), machine);
  const issueNames = [labels.failedRounds, labels.sentBack, labels.fastChecksFailed, labels.fullChecksFailed];
  const failureNames = {
    flagged: labels.serviceFlaggedRequest,
    usageLimit: labels.usageLimit,
    guarded: labels.contextGuard,
    passing: labels.transientFailure,
    unreadable: labels.unreadableResult,
    promptTooLong: labels.promptTooLong,
    unread: labels.unreadableResult,
    offline: labels.offline,
    unavailable: labels.serviceUnavailable,
    held: labels.hostHold,
    ended: labels.endedRound,
    other: labels.otherFailure,
  };
  function frequencies(list, read) {
    const map = new Map();
    for (const r of list) {
      const name = read(r);
      // default: The first event starts the count for its cause.
      map.set(name, (map.get(name) || 0) + 1);
    }
    return [...map].sort((a, b) => b[1] - a[1]);
  }
  const affected = (list) => new Set(list.map((r) => r[2])).size;
  const returnReason = {
    DealtWithNothing: labels.noInputAddressed,
    WaitStands: labels.waitStillOpen,
    WaitAnswerable: labels.answerableWaitStillOpen,
    NotAnEntry: labels.invalidTreeReference,
    NotAnOutput: labels.outputNotAllowed,
    NotHandedIn: labels.requiredOutputMissing,
    UnchangedDialogue: labels.replyMarkedUnchanged,
    NotATest: labels.nonTestFileChanged,
    TreeForm: labels.invalidTreeFormat,
    WordOwed: labels.replyStillOwed,
    QuestionTaken: labels.anotherCellSQuestion,
    TooManyLines: labels.lineLimitExceeded,
    NoPoint: labels.missingReviewFindings,
    NoSuchQuestion: labels.noOpenQuestion,
    Unexplained: labels.protectedEditUnexplained,
    Unreadable: labels.unreadableReturn,
    NotWatched: labels.unknownInput,
    Unanswered: labels.noFollowUpTriggered,
    Uncommitted: labels.uncommittedChanges,
    QuestionAnswered: labels.questionAlreadyAnswered,
    WouldStall: labels.workWouldStall,
    QuestionTwice: labels.duplicateQuestion,
    NoValue: labels.missingChoice,
    UnexplainedExpected: labels.expectedValueEditUnexplained,
    NothingBut: labels.extraOutputs,
    NotAnswered: labels.answerMissing,
    OwnerMessage: labels.answerMissing,
    NotReplied: labels.answerMissing,
    TooManyRequests: labels.tooManyToolRequests,
    TreeUnchanged: labels.treeUnchanged,
    UnchangedNotWritten: labels.unwrittenOutput,
    NotRunBy: labels.inputDidNotTriggerRun,
    NotAChoice: labels.notAChoice,
    UnchangedFirst: labels.firstOutputMarkedUnchanged,
    WrittenOver: labels.newerVersionExists,
    Merging: labels.unfinishedMerge,
    ChoiceChanged: labels.choiceMarkedUnchanged,
  };
  function reasonKeys(r) {
    if (r[1] === 1)
      return Array.from(new Set(r[5].split(', '))).map((k) =>
        Object.hasOwn(returnReason, k) ? returnReason[k] : k.replace(/([a-z])([A-Z])/g, '$1 $2'),
      );
    if (r[1] < 1) return [failureNames[r[5]] || r[5]];
    const steps = Array.from(new Set(r[7].split(', ').filter((s) => s && s !== 'Every other job passed')));
    return steps.length ? steps : [r[5]];
  }
  function reasonsFor(rows) {
    const byReason = new Map();
    for (const r of rows)
      for (const key of reasonKeys(r)) {
        if (!byReason.has(key)) byReason.set(key, []);
        byReason.get(key).push(r);
      }
    return [...byReason].sort(
      ([a, x], [b, y]) => y.length - x.length || affected(x) - affected(y) || a.localeCompare(b),
    );
  }
  let issueType = 0,
    issuePlot = null,
    visibleIssues,
    allCauses = false,
    chosenCause = null;
  const issueColors = [
    'var(--red)',
    'var(--system-return)',
    'var(--system-fast-failure)',
    'var(--system-full-failure)',
  ];
  const issueDash = (j) => (j === 1 ? '5 3' : j === 3 ? '2 3' : '');
  function pointSymbol(j, x, y, r, colors = issueColors) {
    const c = colors[j];
    if (c === C[0] || c === issueColors[0]) return circle(x, y, r, c);
    if (c === C[5]) return circle(x, y, r * 1.15, c) + circle(x, y, r * 0.5, 'var(--card)');
    if (c === issueColors[1] || c === C[3])
      return path(
        'M' +
          x +
          ' ' +
          (y - r * 1.3) +
          'l' +
          r * 1.3 +
          ' ' +
          r * 1.3 +
          ' -' +
          r * 1.3 +
          ' ' +
          r * 1.3 +
          ' -' +
          r * 1.3 +
          ' -' +
          r * 1.3 +
          'Z',
        c,
        0,
        '',
        c,
      );
    if (c === C[4])
      return path('M' + x + ' ' + (y + r * 1.3) + 'l' + r * 1.25 + ' -' + r * 2.3 + 'h-' + r * 2.5 + 'Z', c, 0, '', c);
    if (c === C[1] || c === issueColors[2]) return rect(x - r, y - r, 2 * r, 2 * r, c);
    return path('M' + x + ' ' + (y - r * 1.3) + 'l' + r * 1.25 + ' ' + r * 2.3 + 'h-' + r * 2.5 + 'Z', c, 0, '', c);
  }
  // Place each count beside its point. Use both sides at a crossing, then spread close labels vertically.
  function pointTags(x, points, width, top, bottom, colors = issueColors, leftEdge = 0, mark = x) {
    if (!points.length) return '';
    const gap = 20,
      room = 39 + Math.max(...points.map((p) => String(p.n).length)) * 7.5;
    const lo = Math.min(mark, x),
      hi = Math.max(mark, x);
    const side = width - hi >= room || width - hi > lo - leftEdge ? 1 : -1,
      other = side === 1 ? lo - leftEdge : width - hi;
    const lanes = [[], []];
    for (const point of points.slice().sort((a, b) => a.y - b.y)) {
      const crowd = (lane) => lane.length && point.y - lane.at(-1).y < gap;
      const across = other >= room && crowd(lanes[0]) && (!crowd(lanes[1]) || lanes[0].length > lanes[1].length);
      lanes[across ? 1 : 0].push(point);
    }
    let links = '',
      tags = '';
    lanes.forEach((lane, k) => {
      const sign = k ? -side : side;
      let next = top;
      for (const p of lane) {
        p.tag = Math.max(next, p.y);
        next = p.tag + gap;
      }
      let end = bottom;
      for (const p of lane.slice().reverse()) {
        p.tag = Math.min(p.tag, end);
        end = p.tag - gap;
      }
      for (const { j, y, tag, n } of lane) {
        const color = colors[j],
          w = 20 + String(n).length * 7.5;
        const edge = (sign === 1 ? hi : lo) + sign * (Math.abs(tag - y) > 4 ? 17 : 10),
          left = edge - (sign === 1 ? 0 : w);
        links += line(x, y, edge, tag, color, 1.2);
        tags +=
          '<rect x="' +
          left +
          '" y="' +
          (tag - 8.5) +
          '" width="' +
          w +
          labels.markHeightRxFillVarCardStroke +
          color +
          '" stroke-opacity=".8"/>' +
          pointSymbol(j, left + 7, tag, 3, colors) +
          text(left + w - 4, tag + 4, n, 'end', 'read-count');
      }
    });
    const dots = points.map((p) => circle(x, p.y, 4.3, 'var(--card)') + pointSymbol(p.j, x, p.y, 3.1, colors)).join('');
    return links + dots + tags;
  }
  function markIssueTime(i, refresh = false) {
    const state = issuePlot;
    if (!state || (!refresh && state.column === i)) return;
    state.column = i;
    const { width, top, bottom, tracks, X } = state;
    const cursor = $('issue-cursor');
    if (i < 0) {
      cursor.innerHTML = '';
      return;
    }
    const x = X(i),
      points = tracks
        .map(({ counts, ys }, j) => ({ j, n: counts[i], y: ys[i] }))
        .filter((p) => !expanded('details-button') || p.j === state.focus);
    cursor.innerHTML = pointTags(x, points, width, top, bottom, issueColors, 0, timeX(0, width));
  }
  function issueAxis(j) {
    const { top, bottom, width, tracks } = issuePlot;
    return lineAxis(0, width, top, bottom, issueColors[j], tracks[j]?.peak);
  }
  function focusIssue(preview = -1) {
    const j = preview >= 0 ? preview : expanded('details-button') ? issueType : -1;
    if (issuePlot.focus === j) return;
    issuePlot.focus = j;
    showScale('issue-axis', j, () => issueAxis(j));
    issueNames.forEach((_, k) => {
      highlightSeries($('kind' + k), $('curve' + k), j, k);
    });
    if (issuePlot.column >= 0) markIssueTime(issuePlot.column, true);
  }
  function describeIssue(j, i = pinned) {
    const list =
      i < 0 ? visibleIssues[j] : visibleIssues[j].filter((r) => r[0] >= bins[i].from && r[0] < bins[i].until);
    const lead = reasonsFor(list)[0],
      works = affected(list);
    const title = i < 0 ? issueNames[j] : binLabel(i) + ' · ' + issueNames[j];
    $('alarm-row').innerHTML =
      '<strong>' +
      esc(title) +
      '</strong>' +
      word(list.length + labels.across + works + (works === 1 ? labels.work3 : labels.works)) +
      (j < 2 && list.length
        ? word(
            // default: Unpriced calls contribute nothing to the lower bound marked above.
            (list.some((r) => r[6] == null) ? '≥' : '') + dollars(sum(list.map((r) => r[6] || 0))) + labels.recorded2,
            'num',
          )
        : '') +
      (lead ? word(lead[0] + ' × ' + lead[1].length) : '') +
      (i >= 0 && list.length
        ? frequencies(list, (r) => r[2])
            .slice(0, 3)
            .map((pair) => work(pair[0]))
            .join('')
        : '') +
      (j > 1 ? word(labels.failedRequestsIncludingLaterRetries, 'quiet') : word('', 'grow'));
  }
  function selectIssue(j, open = true) {
    const switching = open && expanded('details-button') && issueType !== j;
    issueType = j;
    allCauses = false;
    chosenCause = null;
    $('details-button').title = open ? labels.hideCauses : labels.showCausesBelowFailuresRetries;
    issueNames.forEach((_, k) => $('kind' + k).setAttribute('aria-expanded', String(open && k === j)));
    describeIssue(j);
    expand('details-button', open, listIssues);
    if (switching) reveal($('alarm-list'));
    focusIssue();
    markIssueTime(pinned, true);
  }
  $('details-button').onclick = () => selectIssue(issueType, !expanded('details-button'));

  function listIssues() {
    const root = $('alarm-list');
    if (root.hidden) return;
    const j = issueType,
      rows = visibleIssues[j],
      groups = reasonsFor(rows),
      mixed = rows.filter((r) => reasonKeys(r).length > 1).length;
    root.onpointerleave = null;
    if (!rows.length) {
      root.innerHTML = word(labels.noEventsInThisSelection, 'quiet');
      return;
    }
    const small = W < 635,
      limit = 8;
    let take = limit;
    while (take < Math.min(groups.length, 10) && groups[take][1].length === groups[take - 1][1].length) take++;
    const shown = allCauses ? groups : groups.slice(0, take);
    const label = j < 2 ? 'reasons' : labels.failedSteps;
    const head = (j === 1 ? labels.sentBackForCorrection : issueNames[j]) + ' · ' + groups.length + ' ' + label;
    root.innerHTML =
      labels.markDivClassRowStrong +
      esc(head) +
      '</strong>' +
      (mixed
        ? word(
            mixed +
              ' ' +
              (mixed === 1 ? labels.eventHas : labels.eventsHave) +
              labels.moreThanOne +
              (j < 2 ? 'reason' : labels.failedStep),
            'quiet',
          )
        : '') +
      word('', 'grow') +
      (groups.length > take
        ? labels.markButtonIdAllReasonsAriaExpanded +
          allCauses +
          '">' +
          (allCauses ? labels.top2 + take : labels.showAll + groups.length) +
          '</button>'
        : '') +
      labels.markDivDivClassGraphIdCausesTabindexRole +
      labels.markDivClassReadIdCauseReadDivDiv;
    if ($('all-reasons'))
      $('all-reasons').onclick = () => {
        allCauses = !allCauses;
        chosenCause = null;
        fold(root, true, listIssues);
      };
    const plot = $('causes'),
      svg = plot.querySelector('svg'),
      width = Math.floor(plot.getBoundingClientRect().width);
    const top = 21,
      dy = small ? 43 : 26,
      yEnd = top + dy * shown.length;
    const x = small ? 0 : Math.min(209, Math.max(163, width * 0.22)),
      last = width - 2;
    const tl = small ? Math.round(width * 0.47) : Math.round(x + (width - x) * 0.48) + 16;
    const barEnd = tl - (small ? 15 : 43),
      length = barEnd - x;
    const slots = slices,
      dx = (last - tl) / columns;
    const max = groups[0][1].length;
    const tracks = shown.map(([name, rs], i) => {
      const byTime = Array.from({ length: slots }, () => []),
        byWork = new Map();
      for (const r of rs) {
        byTime[binAt(r[0])].push(r);
        if (!byWork.has(r[2])) byWork.set(r[2], []);
        byWork.get(r[2]).push(r);
      }
      const split = [...byWork].sort(([a, ra], [b, rb]) => rb.length - ra.length || a - b);
      const cutAt = split.findIndex(([, part]) => (length * part.length) / max < 6),
        segments = split.slice();
      if (cutAt >= 0 && split.length - cutAt > 1) {
        const rest = new Set(split.slice(cutAt).map(([w]) => w));
        segments.splice(cutAt, rest.size, [null, rs.filter((r) => rest.has(r[2]))]);
      }
      return { name, rs, byTime, split, segments, parts: [], i };
    });
    const highest = Math.max(...tracks.map((tr) => Math.max(...tr.byTime.map((part) => part.length))));
    const grouped = tracks.some((t) => t.split.length !== t.segments.length);
    let html =
      text(0, 12, small ? labels.byWork : j < 2 ? labels.reasonOccurrences : labels.stepOccurrences) +
      (small ? '' : text(x, 12, grouped ? labels.byWorkSmallSegmentsGrouped : labels.oneSegmentPerWork)) +
      text(tl, 12, small ? labels.byTime : labels.every + sliceName(step)) +
      (last - tl > 215 ? text(last, 12, labels.peak + highest, 'end') : '') +
      '<g id="cause-highlight"></g>';
    for (const tr of tracks) {
      const { name, rs, byTime, split, segments, i } = tr,
        y = top + i * dy,
        mid = y + (small ? 28 : 13),
        total = rs.length;
      const desc =
        name + ' · ' + total + labels.across + split.length + (split.length === 1 ? labels.work3 : labels.works);
      const nameWidth = small ? width - 48 : x - 10;
      const labelText = name.length * 6.15 > nameWidth ? name.slice(0, Math.floor(nameWidth / 6.15) - 1) + '…' : name;
      html +=
        '<g aria-label="' +
        esc(desc) +
        '"><title>' +
        esc(desc) +
        '</title>' +
        text(0, small ? y + 10 : mid + 4, labelText, 'start', 'label') +
        text(small ? last : tl - 18, small ? y + 10 : mid + 4, total, 'end', 'amount');
      let at = x;
      for (const [w, part] of segments) {
        const span = (length * part.length) / max,
          gap = Math.min(2, span * 0.12);
        tr.parts.push([at, at + span, part, w]);
        html += rect(at, mid - 8, span - gap, 16, w === null ? blue : 'var(--red-text)', w === null ? 0.24 : 1);
        const t = w === null ? affected(part) + labels.works : 'W' + w + (part.length > 1 ? ' × ' + part.length : '');
        if (span > t.length * 7 + 13)
          html += text(at + 6, mid + 4, t, 'start', 'segment-label', w === null ? ink : 'var(--card)');
        at += span;
      }
      html += line(tl, mid + 9, last, mid + 9);
      byTime.forEach((part, k) => {
        if (!part.length) return;
        const h = Math.max(2, 19 * Math.sqrt(part.length / highest)),
          w = dx * binWidth(k),
          gap = Math.min(4, w * 0.2);
        html += rect(tl + binLeft(k) * dx + gap / 2, mid + 9 - h, w - gap, h, blue, 0.86);
      });
      html += '</g>';
    }
    html += timeAxis(tl, last, yEnd + 12, begin, finish);
    svg.setAttribute('height', yEnd + 18);
    svg.setAttribute(
      'aria-label',
      tracks.map((t) => t.name + ' ' + t.rs.length + labels.across + t.split.length + labels.works).join('. '),
    );
    svg.innerHTML = html + labels.markGClassHoverlineIdCauseValueG;
    let current = 0,
      selection = null;
    function show(k, part, which = 0, bin = -1) {
      const tr = tracks[k];
      current = k;
      const sub = part || tr.rs,
        first = cap(which, 0, sub.length - 1),
        r = sub[first];
      const [t, type, w, n, q, code, c, job, rid] = r,
        projectName = projectOf(w);
      const chosen = chosenCause !== null;
      if (selection && (selection[0] !== k || selection[1] !== part)) reveal($('cause-highlight'));
      selection = [k, part, first, bin];
      const y = top + k * dy;
      const mark = tr.parts.find((p) => p[2] === part);
      $('cause-highlight').innerHTML =
        rect(0, y, width, dy, blue, 0.075) +
        bandAt(bin >= 0 ? bin : pinned, tl, last, top, yEnd - top, 0.12) +
        (mark ? rect(mark[0], y + (small ? 18 : 3), mark[1] - mark[0], 20, ink, 0.28) : '');
      const at = bin < 0 ? 0 : tl + binCenter(bin) * dx,
        base = y + (small ? 28 : 13) + 9;
      $('cause-value').innerHTML =
        bin >= 0
          ? pointTags(
              at,
              [{ j: 0, n: part.length, y: base - Math.max(2, 19 * Math.sqrt(part.length / highest)) }],
              last,
              base - 14,
              base - 4,
              C,
              tl,
            )
          : '';
      const segment =
        bin >= 0
          ? word(binLabel(bin) + ' · ' + part.length + labels.here, 'num')
          : mark
            ? (mark[3] === null ? word(affected(part) + labels.groupedWorks) : work(w)) +
              word(sub.length + labels.of + tr.rs.length)
            : '';
      const cost =
        type < 2
          ? word(
              // default: The lower bound counts only known costs and carries a mark for missing ones.
              (sub.some((r) => r[6] === null) ? '≥' : '') + dollars(sum(sub.map((r) => r[6] || 0))) + labels.recorded2,
              'num',
            )
          : '';
      $('cause-read').innerHTML =
        '<strong>' +
        esc(tr.name) +
        '</strong>' +
        word(tr.rs.length + labels.across + tr.split.length + (tr.split.length === 1 ? labels.work3 : labels.works)) +
        segment +
        cost +
        word('', 'grow') +
        (chosen ? labels.markClearSelection : word(labels.selectABarToPin, 'quiet'));
      const target =
        type < 2
          ? runjump(w, n, q)
          : rid && db.repositories[w]
            ? jump(db.repositories[w] + '/actions/runs/' + rid, labels.githubRun, labels.openTheFailedWorkflowOnGitHub)
            : '';
      const back = chosen && sub.length > 1;
      const notes =
        type === 1
          ? reasonKeys(r)
              .filter((name) => name !== tr.name)
              .join(', ')
          : '';
      $('event-read').innerHTML =
        (back
          ? labels.markButtonIdEarlierTitlePreviousEventByTime +
            (first === sub.length - 1 ? 'disabled' : '') +
            labels.markEarlierButtonIdLaterTitleNextEventBy +
            (!first ? 'disabled' : '') +
            '>Later</button>'
          : '') +
        word(first ? labels.event + (sub.length - first) + labels.of + sub.length : labels.latest, 'quiet') +
        word(stamp(t), 'num') +
        work(w) +
        word(projectName) +
        (type < 2 ? word(job, 'num') : '') +
        target +
        (notes ? word(labels.also + notes, 'quiet') : '');
      if (back) {
        $('earlier').onclick = () => {
          chosenCause = [k, part, first + 1, bin];
          show(...chosenCause);
        };
        $('later').onclick = () => {
          chosenCause = [k, part, first - 1, bin];
          show(...chosenCause);
        };
      }
      if (chosen) $('unpin').onclick = clear;
    }
    function clear() {
      chosenCause = null;
      const k = pinned < 0 ? -1 : tracks.findIndex((tr) => tr.byTime[pinned].length);
      if (k >= 0) show(k, tracks[k].byTime[pinned], 0, pinned);
      else show(0, null);
    }
    function locate(e) {
      const b = plot.getBoundingClientRect(),
        pos = e.clientX - b.left,
        k = Math.floor((e.clientY - b.top - top) / dy);
      if (k < 0 || k >= tracks.length) return false;
      const tr = tracks[k];
      const i = pos >= tl ? binIndex((pos - tl) / (last - tl)) : -1;
      const part = i >= 0 ? tr.byTime[i] : tr.parts.find(([a, b]) => pos >= a && pos < b)?.[2];
      show(k, part?.length ? part : null, 0, part?.length ? i : -1);
      return true;
    }
    plot.readTime = () => {
      if (!chosenCause || chosenCause[3] >= 0) clear();
    };
    plot.onpointermove = (e) => {
      if (!chosenCause && e.clientX - plot.getBoundingClientRect().left < tl) locate(e);
    };
    plot.onpointerleave = (e) => {
      if (!chosenCause && !root.contains(e.relatedTarget)) clear();
    };
    root.onpointerleave = () => {
      if (!chosenCause) clear();
    };
    plot.onclick = (e) => {
      if (locate(e)) {
        chosenCause = selection;
        show(...chosenCause);
      }
    };
    plot.onkeydown = (e) => {
      if (!['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Enter', 'Escape'].includes(e.key)) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') return clear();
      if (e.key === 'Enter') {
        if (chosenCause) return clear();
        chosenCause = selection;
        return show(...selection);
      }
      const [k, part, r, b] = selection;
      chosenCause =
        e.key === 'ArrowUp' || e.key === 'ArrowDown'
          ? [cap(current + (e.key === 'ArrowUp' ? -1 : 1), 0, tracks.length - 1), null, 0, -1]
          : [k, part, cap(r + (e.key === 'ArrowLeft' ? 1 : -1), 0, (part || tracks[k].rs).length - 1), b];
      show(...chosenCause);
    };
    clear();
    placeGuides('time');
  }
  function monitor() {
    const box = $('alarms'),
      totals = [0, 0];
    for (const [t, k, w] of db.ciEvents) if (t >= start && t < finish && passes(w)) totals[k]++;
    box.style.setProperty('--monitor-left', L + 'px');
    box.style.setProperty('--monitor-right', W - R + 'px');
    const plot = $('issue-plot'),
      svg = plot.querySelector('svg'),
      width = plot.getBoundingClientRect().width;
    const top = 10,
      bottom = 115,
      dx = width / columns,
      X = (i) => binCenter(i) * dx;
    visibleIssues = issueNames.map(() => []);
    for (const row of db.issues)
      if (row[0] >= start && row[0] < finish && passes(row[2])) visibleIssues[row[1]].push(row);
    const tracks = visibleIssues.map((rows) => {
      const counts = new Array(slices).fill(0);
      for (const r of rows) counts[binAt(r[0])]++;
      const peak = Math.max(...counts),
        ys = counts.map((n) => bottom - (n / Math.max(1, peak)) * (bottom - top));
      return { counts, peak, ys };
    });
    issuePlot = { tracks, X, width, top, bottom, focus: null, column: -1 };
    $('issue-note').textContent =
      (step === H ? labels.hourlyCounts : sliceName(step) + labels.intervals) + labels.independentScales;
    $('issue-note').title = labels.eachLineGoesFromZeroToItsPeak;
    $('issue-legend').innerHTML = tracks
      .map(({ peak }, j) => {
        const n = visibleIssues[j].length,
          label = issueNames[j];
        const side = j >= 2 ? (medium ? '/' : ' / ') + totals[j - 2] : '';
        const title =
          (j === 2 ? labels.fastFailedTitle + ' ' : j === 3 ? labels.fullFailedTitle + ' ' : '') +
          label +
          ' · ' +
          n +
          side +
          labels.across +
          affected(visibleIssues[j]) +
          labels.worksPeak +
          peak +
          labels.inOneIntervalSelectToInspectCausesAnd;
        return (
          labels.markButtonTypeButtonIdKind +
          j +
          '" style="--series:' +
          issueColors[j] +
          '" title="' +
          esc(title) +
          '" aria-expanded="' +
          (expanded('details-button') && issueType === j) +
          '" aria-controls="alarm-list">' +
          labels.markSvgViewBoxAriaHiddenTrue +
          line(0, 6, 16, 6, issueColors[j], 1.6, 1, issueDash(j)) +
          pointSymbol(j, 8, 6, 3.4) +
          '</svg>' +
          word(label) +
          '<b>' +
          n +
          word(side, 'ci-total') +
          '</b></button>'
        );
      })
      .join('');
    const dense = dx < 8;
    let out = '<g id="issue-axis"></g>';
    tracks.forEach(({ ys, counts }, j) => {
      let d = '',
        dots = '';
      for (let i = 0; i < ys.length; i++) {
        const x = X(i),
          y = ys[i];
        if (i === 0 || (!counts[i] && !counts[i - 1])) d += 'M' + x + ' ' + y;
        else d += 'L' + x + ' ' + y;
        if (counts[i] && (!dense || ys.length === 1)) dots += pointSymbol(j, x, y, 2.3);
      }
      out +=
        labels.markGClassSeriesIdCurve +
        j +
        labels.markPathClassCurveD2 +
        d +
        labels.markFillNoneStroke +
        issueColors[j] +
        '" stroke-dasharray="' +
        issueDash(j) +
        '" stroke-width="' +
        (dense ? 1.1 : 1.6) +
        labels.markStrokeLinecapRoundStrokeLinejoinRound +
        dots +
        '</g>';
    });
    if (!tracks.some((t) => t.peak))
      out += text(width / 2, (top + bottom) / 2 - 6, labels.noRecordedEvents, 'middle', 'label');
    svg.setAttribute('height', bottom + 20);
    svg.setAttribute('aria-label', tracks.map(({ peak }, j) => issueNames[j] + labels.peak2 + peak).join('. '));
    svg.innerHTML = out + timeAxis(0, width, bottom + 16, start, finish) + labels.markGIdIssueCursorClassHoverlineG;
    issueNames.forEach((_, j) => {
      const btn = $('kind' + j);
      btn.onclick = () => selectIssue(j, j !== issueType || !expanded('details-button'));
      btn.onpointerenter = btn.onfocus = () => {
        focusIssue(j);
        describeIssue(j);
      };
      btn.onpointerleave = btn.onblur = () => {
        focusIssue(-1);
        describeIssue(issueType);
      };
    });
    plot.onpointermove = (e) => {
      const bb = svg.getBoundingClientRect(),
        x = e.clientX - bb.left,
        y = e.clientY - bb.top;
      const i = binIndex(x / width),
        neighbor = cap(i + (x < X(i) ? -1 : 1), 0, slices - 1);
      const f = i === neighbor ? 0 : (x - X(i)) / (X(neighbor) - X(i));
      let nearest = -1,
        best = 7;
      if (!expanded('details-button'))
        tracks.forEach(({ counts, ys }, j) => {
          if (!counts[i] && !counts[neighbor]) return;
          const distance = Math.abs(y - (ys[i] + f * (ys[neighbor] - ys[i])));
          if (distance < best) {
            nearest = j;
            best = distance;
          }
        });
      focusIssue(nearest);
    };
    plot.onpointerleave = () => focusIssue(-1);
    plot.onkeydown = (e) => stepCursor(e, false);
    focusIssue();
    markIssueTime(pinned);
    describeIssue(issueType);
    listIssues();
    // default: Only a failed read needs a notice.
    $('archive-summary').textContent = db.loadError || '';
    if (!$('engine-inspect').hidden) machine();
  }
  function meterGroup(title, rows, fmt, ceiling) {
    const max = ceiling || Math.max(1, ...rows.map((x) => x[1]));
    return (
      '<div><h3>' +
      esc(title) +
      '</h3>' +
      rows
        .map(
          ([k, v, note]) =>
            labels.markDivClassMeterlineTitle +
            esc(note || k) +
            '">' +
            word(k, 'category') +
            labels.markIStyleWidth2 +
            (v / max) * 100 +
            '%"></i></span>' +
            word(fmt(v), 'num') +
            '</div>',
        )
        .join('') +
      '</div>'
    );
  }
  function machine() {
    const archived = new Map();
    for (const [from, to, reason, w] of db.archived) {
      if (!passes(w)) continue;
      const ms = Math.min(to, finish) - Math.max(from, start);
      if (ms <= 0) continue;
      // default: Each cause starts with no completed stops or time.
      const row = archived.get(reason) || { reason, stops: 0, totalMs: 0, longestMs: 0 };
      row.stops++;
      row.totalMs += ms;
      row.longestMs = Math.max(row.longestMs, ms);
      archived.set(reason, row);
    }
    const w = { by: [...archived.values()] };
    const names = {
      stopping: labels.stopping,
      host_fault: labels.hostFault,
      usage_limit: labels.usageLimit,
      account_usage_limit: labels.accountLimit,
      no_runner: labels.noRunner,
      owner: labels.owner,
      items: labels.otherItems,
      slot: labels.agentSlot,
      turn: labels.mergeTurn,
      paused: labels.paused,
      usageLimit: labels.usageLimit,
      offline: labels.offline,
      unavailable: labels.unavailable,
      hostLimit: labels.hostLimit,
      hostFault: labels.hostFault,
      noRunner: labels.noRunner,
    };
    const waits = w.by
      .filter((r) => r.stops)
      .sort((a, b) => b.stops - a.stops)
      .map((r) => [
        names[r.reason] || r.reason,
        r.stops,
        duration(r.totalMs) + labels.inTotalLongest + duration(r.longestMs),
      ]);
    const samples = bins.map(() => []);
    for (const row of db.load) if (row[0] >= start && row[0] < finish) samples[binAt(row[0])].push(row);
    const calls = samples.flat(),
      requests = sum(calls.map((r) => r[5])),
      fails = sum(calls.map((r) => r[6])),
      aborts = sum(calls.map((r) => r[7]));
    $('engine-inspect').innerHTML =
      labels.markWaitsAmpLoad +
      word(stamp(start) + ' – ' + stamp(finish) + labels.recordedWaitsEngineLoadCoversAllProjects, 'quiet') +
      '</div>' +
      labels.markDivClassMonitorRecap +
      meterGroup(labels.waitsByCount, waits, String) +
      meterGroup(
        labels.totalTimeWaiting,
        w.by
          .filter((r) => r.stops)
          .sort((a, b) => b.totalMs - a.totalMs)
          .map((r) => [names[r.reason] || r.reason, r.totalMs]),
        duration,
      ) +
      '</div>' +
      labels.markEngineLoad +
      word(
        calls.length
          ? short(requests) + labels.requests + fails + labels.failed + aborts + labels.abortedGapsAreUnsampled
          : labels.noLoadSamples,
        'quiet',
      ) +
      '</div>' +
      labels.markSvgIdRuntimeRoleImgAriaLabelCPU;
    const svg = $('runtime');
    const readings = [];
    let s = '';
    for (let j = 0; j < 3; j++) {
      const y = 34 + j * 39;
      const vals = samples.map((rows) =>
        !rows.length
          ? null
          : j === 0
            ? (100 * sum(rows.map((r) => r[2]))) / sum(rows.map((r) => r[1]))
            : j === 1
              ? Math.max(...rows.map((r) => r[4]))
              : sum(rows.map((r) => r[5])),
      );
      const max = Math.max(...vals),
        fmt = (v) => (j === 0 ? v.toFixed(1) + '%' : j === 1 ? v + labels.ms : short(v));
      s +=
        text(0, y - (compact ? 18 : 9), [labels.cpuOneCore, labels.longestLoop, labels.requests2][j]) +
        text(
          compact ? 0 : L - 16,
          y - (compact ? 3 : 9),
          calls.length ? fmt(max) : '—',
          compact ? 'start' : 'end',
          '',
          ink,
        ) +
        line(L, y, R, y);
      readings.push({ y, vals, max, fmt });
      s += strips(L, R, y, vals, max, 30);
    }
    svg.innerHTML = s + timeAxis(L, R, 131, start, finish) + labels.markGIdRuntimeCursorPointerEventsNoneG;
    function read(i) {
      if (i < 0) {
        $('runtime-cursor').innerHTML = '';
        return;
      }
      const x = L + (binCenter(i) * (R - L)) / columns;
      let tags = '';
      for (const { vals, max, y, fmt } of readings) {
        if (vals[i] == null) continue;
        const at = y - 30 * (max ? vals[i] / max : 0);
        tags += pointTags(x, [{ j: 0, n: fmt(vals[i]), y: at }], R, y - 26, y - 5, C, L);
      }
      $('runtime-cursor').innerHTML = tags;
    }
    svg.readTime = read;
    read(pinned);
    placeGuides('time');
  }

  const programs = [labels.codex, labels.claude],
    palette = [C[0], C[1]],
    metricNames = [labels.cacheHit, labels.contextRound, labels.changes];
  const reasonLabels = {
    Architect: labels.architectRequest,
    Changed: labels.promptOrReturnFormat,
    Flagged: labels.serviceFlagged,
    Model: labels.modelChange,
    Program: labels.agentChange,
    Limit: labels.sessionLimit,
    Guarded: labels.contextGuard,
    TooLong: labels.promptTooLong,
    Account: labels.accountChange,
    Owner: labels.ownerRequest,
    Lost: labels.sessionLost,
  };
  const agentValue = (v, j) =>
    v == null
      ? '—'
      : j === 0
        ? (100 * v).toFixed(1) + '%'
        : j === 1
          ? short(Math.round(v))
          : v > 0 && v < 0.05
            ? '<0.1'
            : String(+v.toFixed(1));
  let agentFilter = -1,
    agentPlotState = null;
  function summarizeAgent(xs) {
    if (!xs.length) return { xs, values: [null, null, null] };
    // A round whose tokens are not all counted gives no share read from the cache.
    const counted = xs.filter((r) => r[9]);
    const hit = sum(counted.map((r) => r[3])),
      total = hit + sum(counted.map((r) => r[4])),
      growth = xs.filter((r) => r[5] != null);
    const known = xs.filter((r) => r[8]);
    const changes = known.length ? known.filter((r) => r[7]).length : null;
    return {
      xs,
      changes,
      observed: known.length,
      values: [
        total ? hit / total : null,
        growth.length ? sum(growth.map((r) => r[5])) / growth.length : null,
        changes == null ? null : (100 * changes) / known.length,
      ],
    };
  }
  function plotAgents() {
    const data = db.agents.filter((r) => r[0] >= begin && r[0] < finish && passes(r[1]));
    const n = slices,
      width = R - L,
      dx = width / columns;
    const by = programs.map((p) => data.filter((r) => r[2] === p.toLowerCase()));
    const totals = by.map(summarizeAgent),
      sets = by.map((rows) => {
        const buckets = Array.from({ length: n }, () => []);
        for (const r of rows) buckets[binAt(r[0])].push(r);
        return buckets.map(summarizeAgent);
      });
    if (agentFilter >= 0 && !by[agentFilter].length) agentFilter = -1;
    const available = [0, 1].filter((p) => by[p].length);
    const selectedAgents = () => available.filter((p) => agentFilter < 0 || agentFilter === p);
    $('agent-key').innerHTML = programs
      .map(
        (p, i) =>
          labels.markButtonStyleSeries +
          palette[i] +
          '" title="' +
          (by[i].length ? labels.selectToHighlight + p : labels.noCompleted + p + labels.roundsInThisSelection) +
          '" aria-pressed="' +
          (agentFilter === i) +
          '" ' +
          (!by[i].length ? 'disabled' : '') +
          labels.markSvgWidthHeight +
          line(0, 6, 19, 6, palette[i], 2, 1, i ? '4 2' : '') +
          pointSymbol(i, 9, 6, 2.6, palette) +
          '</svg>' +
          p +
          ' · ' +
          (by[i].length ? by[i].length.toLocaleString('en-US') + labels.rounds2 : labels.noRounds) +
          '</button>',
      )
      .join('');
    const el = $('usage-trends'),
      svg = el.querySelector('svg');
    const incomplete = data.some((r) => r[5] == null || !r[8] || !r[9]);
    $('agents-note').textContent = (incomplete ? labels.partialRecords : '') + labels.sessionChangesPerRounds;
    if (!available.length) {
      el.onpointermove = el.onpointerleave = el.onclick = el.onkeydown = null;
      agentPlotState = null;
      $('agent-works').disabled = true;
      toggleAgentWorks(false);
      svg.setAttribute('height', 66);
      svg.innerHTML =
        text(W / 2, 23, labels.noCompletedAgentRoundsInThisSelection, 'middle') +
        line(L, 43, R, 43) +
        timeAxis(L, R, 58, begin, finish);
      $('agent-read').textContent = '';
      return;
    }
    $('agent-works').disabled = false;
    const dy = compact ? 49 : 41,
      top = 4,
      h = top + 3 * dy;
    const X = (i) => L + binCenter(i) * dx,
      ys = [];
    let out = '';
    for (let j = 0; j < 3; j++) {
      const nums = available.flatMap((p) => sets[p].map((o) => o.values[j]).filter((v) => v != null)),
        max = j === 0 ? 1 : Math.max(1, ...nums);
      const floor = j === 0 ? Math.max(0, Math.floor((Math.min(0.95, ...nums) - 0.005) * 20) / 20) : 0;
      const y = top + (j + 1) * dy - 5,
        Y = (v) => y - ((dy - 11) * (v - floor)) / (max - floor);
      const extent = j === 0 ? Math.round(100 * floor) + '%' : agentValue(max, j);
      out += text(0, y - (compact ? 27 : 12), metricNames[j], 'start', 'label') + line(L, y, R, y);
      out += text(
        narrow ? L - 5 : R + 5,
        narrow ? y - 27 : j === 0 ? y : y - (dy - 10) + 4,
        narrow && j === 0 ? '' : extent,
        narrow ? 'end' : 'start',
        'axis',
      );
      if (j === 0 && !narrow)
        out += line(L, Y(1), R, Y(1), grid, 1, 1, '3 4') + text(R + 5, Y(1) + 4, '100%', 'start', 'axis');
      const textSpan = compact ? L - 8 : L - 122;
      available.forEach((p, k) => {
        const tx = compact
          ? (textSpan * k) / available.length
          : L - 9 - (available.length - k - 1) * Math.min(68, textSpan * 0.57);
        out += text(
          tx,
          compact ? y - 6 : y - 12,
          agentValue(totals[p].values[j], j),
          compact ? 'start' : 'end',
          'val',
          palette[p],
        );
      });
      ys.push(Y);
    }
    available.forEach((p, k) => {
      let layer = '';
      for (let j = 0; j < 3; j++) {
        const Y = ys[j];
        let pathD = '',
          prev = false,
          points = '';
        sets[p].forEach((s, i) => {
          const v = s.values[j];
          if (v == null) {
            prev = false;
            return;
          }
          const x = X(i),
            y = Y(v);
          if (j < 2) {
            pathD += (prev ? 'L' : 'M') + x + ',' + y;
            if (dx >= 8) points += pointSymbol(p, x, y, 2.25, palette);
            else if (!prev && sets[p][i + 1]?.values[j] == null) points += circle(x, y, 1.25, palette[p]);
            prev = true;
          } else if (v) {
            const col = dx * binWidth(i),
              width = col - Math.min(col * 0.2, 4),
              w = width / available.length;
            points += rect(x - width / 2 + k * w, y, w, Y(0) - y, palette[p], 0.86);
          } else if (dx > 4) points += line(x - 2, y - 1, x + 2, y - 1, palette[p], 1.5, 0.6);
        });
        layer += path(pathD, palette[p], 1.45, p ? '5 3' : '') + points;
      }
      out += labels.markGClassSeriesIdAgentSeries + p + '">' + layer + '</g>';
    });
    out += timeAxis(L, R, h + 11, begin, finish) + labels.markGClassHoverlineIdAgentCursorG;
    svg.setAttribute('height', h + 16);
    svg.innerHTML = out;
    agentPlotState = { sets, show: selectedAgents(), n, dx, h, dy, totals, ys, X, top, available };
    const keys = [...$('agent-key').children];
    const highlight = (p) => {
      for (const other of available) highlightSeries(keys[other], $('agent-series' + other), p, other);
    };
    keys.forEach((b, p) => {
      b.onclick = () => {
        agentFilter = agentFilter === p ? -1 : p;
        keys.forEach((button, i) => button.setAttribute('aria-pressed', String(agentFilter === i)));
        highlight(agentFilter);
        agentPlotState.show = selectedAgents();
        readAgent(pinned);
        if (expanded('agent-works')) {
          drawAgentDetail();
          reveal($('changes'));
        }
      };
      b.onpointerenter = b.onfocus = () => {
        if (available.includes(p)) highlight(p);
      };
      b.onpointerleave = b.onblur = () => highlight(agentFilter);
    });
    highlight(agentFilter);
    el.onkeydown = (e) => stepCursor(e, false);
    readAgent(pinned);
    if (expanded('agent-works')) drawAgentDetail();
    placeGuides('time');
  }
  function readAgent(i) {
    if (!agentPlotState) return;
    const { sets, show, ys, X, top, dy } = agentPlotState;
    const x = X(i);
    const cursor = ys
      .map((Y, j) => {
        const tags = show.flatMap((p) => {
          const v = sets[p][i].values[j];
          return v == null ? [] : [{ j: p, y: Y(v), n: agentValue(v, j) }];
        });
        return pointTags(x, tags, R, top + j * dy + 6, top + (j + 1) * dy - 7, palette, L, timeX(L, R));
      })
      .join('');
    $('agent-cursor').innerHTML = cursor;
    $('agent-read').innerHTML =
      word(binLabel(i), 'num') +
      show
        .map((p) => {
          const a = sets[p][i];
          if (!a.xs.length) return word(programs[p] + labels.noRounds2);
          const count = a.changes == null ? labels.unknown : String(a.changes);
          const partial = a.observed < a.xs.length;
          const unit = a.observed === 1 ? labels.round : labels.rounds2;
          const measured = !a.observed
            ? labels.unknown2 + a.xs.length + (a.xs.length === 1 ? labels.round : labels.rounds2)
            : count +
              (a.changes === 1 ? labels.change : labels.changes2) +
              ' / ' +
              a.observed +
              (partial ? labels.known : '') +
              unit;
          return labels.markSpanStyleColor + palette[p] + '">' + programs[p] + '</span>' + word(measured);
        })
        .join('');
  }
  function toggleAgentWorks(on) {
    const button = $('agent-works');
    button.title = on ? labels.hideWorks : labels.showTheTopWorksAndSessionChangesIn;
    expand('agent-works', on, drawAgentDetail);
  }
  $('agent-works').onclick = () => toggleAgentWorks(!expanded('agent-works'));
  function drawAgentDetail() {
    if (!agentPlotState) return;
    const root = $('changes'),
      agentBin = pinned;
    const { sets, show } = agentPlotState;
    const uncached = (r) => r[4];
    const measures = [
      [labels.uncachedInput, uncached, short],
      [labels.contextAdded, (r) => r[5], short],
      [labels.sessionChanges, (r) => (!r[8] ? null : Number(!!r[7])), String],
      [labels.compactions, (r) => r[6], String],
    ];
    const parts = show.map((p) => {
      const rows = sets[p][agentBin].xs;
      const causes = frequencies(
        rows.filter((r) => r[7] && r[8]),
        (r) => (Object.hasOwn(reasonLabels, r[7]) ? reasonLabels[r[7]] : r[7]),
      );
      const groups = measures.map(([title, get, format]) => {
        const values = new Map();
        let missing = 0;
        for (const r of rows) {
          const n = get(r);
          if (n == null) {
            missing++;
            continue;
          }
          // default: The first round starts the total for its work.
          if (n) values.set(r[1], (values.get(r[1]) || 0) + n);
        }
        const ranked = [...values].sort((a, b) => b[1] - a[1]).slice(0, 5);
        // The input of a round whose tokens are not all counted is at least so much.
        const partial = new Set(get === uncached ? rows.filter((r) => !r[9]).map((r) => r[1]) : []);
        return { title, ranked, format, missing, partial };
      });
      return { p, rows, causes, groups };
    });
    // default: A group without works contributes nothing to the common scale.
    const maxima = measures.map((_, i) => Math.max(1, ...parts.map((a) => a.groups[i].ranked[0]?.[1] || 0)));
    // default: A group without changes contributes nothing to the common scale.
    const most = Math.max(1, ...parts.map((a) => a.causes[0]?.[1] || 0));
    root.innerHTML =
      labels.markDivClassRow +
      word(binLabel(agentBin), 'num') +
      word(labels.topWorksTotalsInInterval, 'quiet') +
      labels.markDivDivClassByAgent +
      parts
        .map(({ p, rows, causes, groups }) => {
          const header =
            labels.markStrongStyleColor +
            palette[p] +
            '">' +
            programs[p] +
            '</strong> ' +
            word(rows.length + (rows.length === 1 ? labels.round : labels.rounds2), 'quiet');
          if (!rows.length) return '<div>' + header + '</div>';
          const bars = groups
            .map(({ title, ranked, missing, format, partial }, j) => {
              const note = missing ? (missing === rows.length ? labels.unavailable : labels.partialRecords2) : '';
              const head = '<h3>' + title + (note ? ' · ' + note : '') + '</h3>';
              const items = ranked
                .map(
                  ([id, v]) =>
                    labels.markDivClassMeterlineTitle +
                    esc(title + ' · ' + atLeast(partial.has(id)) + v.toLocaleString('en-US')) +
                    '">' +
                    work(id) +
                    labels.markIStyleWidth2 +
                    (100 * v) / maxima[j] +
                    '%"></i></span>' +
                    word(atLeast(partial.has(id)) + format(v), 'num') +
                    '</div>',
                )
                .join('');
              return '<div>' + head + (items || word(note ? '—' : labels.noneRecorded, 'quiet')) + '</div>';
            })
            .join('');
          const reasons = causes.length ? meterGroup(labels.whySessionsChanged, causes, String, most) : '';
          return (
            labels.markDivStyleAgentColor +
            palette[p] +
            '">' +
            header +
            labels.markDivClassAgentSplit +
            bars +
            '</div>' +
            reasons +
            '</div>'
          );
        })
        .join('') +
      '</div>';
  }
  const groupNames = [labels.codex, labels.claude, labels.mixed, labels.unknown];
  const groupInk = [C[0], C[1], axisCol, ink];
  function compactionPlot() {
    const root = $('work-compactions'),
      el = $('work-points'),
      svg = el.querySelector('svg');
    const cohort = workRows.map((m, i) => {
      const [kind, count] = db.mergedPrograms[m[1]];
      return { kind, count, i, m };
    });
    root.selectPoint = null;
    if (!cohort.length) {
      el.onpointermove = el.onclick = el.onpointerleave = el.onkeydown = null;
      svg.setAttribute('aria-label', labels.noMergedWorksInThisInterval);
      svg.setAttribute('height', 66);
      svg.innerHTML =
        text(W / 2, 23, labels.noMergedWorksInThisInterval, 'middle') +
        line(L, 43, R, 43) +
        timeAxis(L, R, 58, begin, finish);
      $('work-detail').textContent = '';
      return;
    }
    const visible = groupNames.map((_, k) => cohort.filter((pt) => pt.kind === k)).filter((xs) => xs.length);
    const max = Math.max(1, ...cohort.map((r) => r.count)),
      dy = compact ? 53 : 42;
    const l = L,
      r = R,
      top = 7,
      bottom = top + visible.length * dy;
    const X = (t) => l + ((t - begin) * (r - l)) / (finish - begin);
    const Y = (i, v) => top + (i + 1) * dy - 7 - Math.sqrt(v / max) * (dy - 14);
    const q = max >= 12 ? Math.round(max / 4) : 0;
    let drawing = '<g id="work-cursor"></g>',
      points = [];
    visible.forEach((xs, j) => {
      const p = xs[0].kind,
        c = groupInk[p],
        base = Y(j, 0),
        avg = sum(xs.map((a) => a.count)) / xs.length;
      const at = compact ? base - 23 : base - 11;
      const name = groupNames[p];
      const summary = xs.length + (xs.length === 1 ? labels.work3 : labels.works);
      drawing += text(0, at, name, 'start', 'label', c) + text(l - 9, at, avg.toFixed(2), 'end', 'amount', ink);
      drawing += text(compact ? 0 : 75, compact ? base - 5 : at, summary);
      drawing += line(l, base, r, base) + line(l, Y(j, max), r, Y(j, max), grid, 1, 1, '3 4');
      if (!narrow)
        drawing += text(r + 6, Y(j, max) + 3, max, 'start', 'axis') + text(r + 6, base + 2, 0, 'start', 'axis');
      if (q && max > 16)
        drawing +=
          line(l, Y(j, q), r, Y(j, q), grid, 1, 0.75, '2 4') +
          (!narrow ? text(r + 6, Y(j, q) + 3, q, 'start', 'axis') : '');
      xs.forEach((a) => {
        const x = X(a.m[0]),
          y = Y(j, a.count);
        points.push({ ...a, x, y, j });
        if (a.count) drawing += line(x, base, x, y, c, 1.7, 0.72);
        drawing += circle(x, y, xs.length > 110 ? 1.65 : 2.35, c);
      });
    });
    svg.innerHTML = drawing + timeAxis(l, r, bottom + 11, begin, finish) + '<g id="work-marker"></g>';
    svg.setAttribute('height', bottom + 16);
    svg.setAttribute(
      'aria-label',
      visible
        .map(
          (xs) =>
            groupNames[xs[0].kind] +
            ' · ' +
            xs.length +
            labels.works2 +
            (sum(xs.map((a) => a.count)) / xs.length).toFixed(2) +
            labels.compactionsPerWork,
        )
        .join('. '),
    );
    svg.pickWork = (e) => {
      const bounds = svg.getBoundingClientRect(),
        x = e.clientX - bounds.left,
        y = e.clientY - bounds.top;
      const lane = cap(Math.floor((y - top) / dy), 0, visible.length - 1);
      const dist = (pt) => Math.hypot(pt.x - x, pt.y - y);
      const matches = points.filter((pt) => pt.j === lane && Math.abs(pt.x - x) <= 7);
      if (!matches.length) return;
      return matches.reduce((a, b) => (dist(a) <= dist(b) ? a : b)).i;
    };
    el.onkeydown = (e) => stepCursor(e, true);
    root.selectPoint = (i) => {
      const pt = points.find((p) => p.i === i);
      if (!pt) return;
      const { m, x, y, kind, count } = pt;
      $('work-marker').innerHTML = pointTags(
        x,
        [{ j: kind, n: count, y }],
        r,
        top + pt.j * dy + 5,
        top + (pt.j + 1) * dy - 8,
        groupInk,
        l,
      );
      $('work-detail').innerHTML =
        work(m[1]) +
        word(projectOf(m[1])) +
        word(groupNames[kind]) +
        word(count + (count === 1 ? labels.compaction : labels.compactions4), 'num') +
        word(labels.merged2 + stamp(m[0]));
    };
    root.selectPoint(selected);
  }

  const machines = machineBand($('machines'), { text, rect, line, circle, path, work, word, esc });
  reset();
  const header = shadow.querySelector('.headline');
  const resize = new ResizeObserver(() => {
    host.style.setProperty('--nav-height', header.offsetHeight + 'px');
    if (width() !== W && width() > 0) {
      scope = null;
      draw();
    }
  });
  resize.observe(host);
  resize.observe(header);

  return {
    machines,
    get current() {
      return [cut + start, cut + finish];
    },
    get following() {
      return finish === 0;
    },
    get dragging() {
      return !!(gesture || pinch);
    },
    notice(message) {
      $('read-notice').textContent = message;
    },
    updateChanges(next) {
      const changed = db.merges.some(([, id]) => {
        const a = changes.get(id),
          b = next.get(id);
        return a?.added !== b?.added || a?.removed !== b?.removed;
      });
      changes = next;
      if (changed) reset(false);
    },
    update(next, windowMs) {
      const name = db.projects[project];
      const shift = cut - next.cut;
      db = next;
      cut = db.cut;
      lookback = db.first;
      ranges[3] = -lookback;
      project = db.projects.indexOf(name);
      projects();
      if (windowMs) {
        start = windowMs[0] - cut;
        finish = windowMs[1] - cut;
        zoomTrail = [];
      } else if (finish !== 0) {
        start += shift;
        finish += shift;
      }
      if (timeMark != null) timeMark += shift;
      if (workMark != null) workMark += shift;
      scope = null;
      scopeSignature = '';
      reset();
    },
    dispose() {
      controller.abort();
      resize.disconnect();
      cancelAnimationFrame(frame);
      shadow.replaceChildren();
    },
  };
}
