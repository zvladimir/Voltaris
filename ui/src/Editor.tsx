import {
  Background,
  BackgroundVariant,
  type Connection,
  Controls,
  type Edge,
  type FinalConnectionState,
  MiniMap,
  type OnSelectionChangeParams,
  ReactFlow,
  ReactFlowProvider,
  useEdgesState,
  useNodesState,
  useReactFlow,
} from "@xyflow/react";
import { useCallback, useEffect, useRef } from "react";
import { COMPONENT_MIME } from "./dnd";
import { renderSchematic } from "./editor/snapshot";
import { useMcpBenchmark, useMcpView } from "./editor/mcpView";
import BlockNodeView from "./editor/BlockNode";
import { type Pick, pick } from "./editor/pick";
import BlockTip from "./editor/BlockTip";
import { useMarquee } from "./editor/useMarquee";
import { useTip } from "./editor/useTip";
import ChartNode from "./editor/ChartNode";
import PageNode from "./editor/PageNode";
import { type Carry, carriedPositions, insidePage } from "./editor/pageCarry";
import Overview from "./editor/Overview";
import { syncEdges, syncNodes } from "./editor/sync";
import TableNode from "./editor/TableNode";
import TextNode from "./editor/TextNode";
import type { AnyNode } from "./editor/types";
import { useViewport } from "./editor/useViewport";
import Wire, { useWireGeometry, WireGeometryContext } from "./editor/Wire";
import { log } from "./diag";
import * as ipc from "./ipc";
import type { DraggedPort } from "./ipc";
import GroupFrames from "./GroupFrames";
import { junctionCorner, nearestOnPolyline } from "./junction";
import { styleClasses, styleVars } from "./schematicStyle";
import { schematicIsDark, useSettings } from "./settings";
import { useStore } from "./store";

const nodeTypes = {
  block: BlockNodeView,
  chart: ChartNode,
  table: TableNode,
  text: TextNode,
  page: PageNode,
};

const edgeTypes = { wire: Wire };


function Canvas() {
  const dark = useSettings((s) => schematicIsDark(s));
  const style = useSettings((s) => s.schematic);
  const showMinimap = useSettings((s) => s.showMinimap);
  const project = useStore((s) => s.doc?.project);
  const result = useStore((s) => s.doc?.result);
  const timelineData = useStore((s) => s.timelineData);
  // Curves of a transient run are drawn on the blocks only while they belong to this model.
  const transient = useStore((s) =>
    s.transient && s.transient.model_hash === s.doc?.model_hash
      ? s.transient.timeline
      : null
  );
  const stale = useStore((s) => s.doc?.result_stale ?? false);
  const findings = useStore((s) => s.doc?.findings);
  const formulaErrors = useStore((s) => s.doc?.formula_errors);
  const activeScenario = useStore((s) => s.doc?.active_scenario ?? null);
  const exporting = useStore((s) => s.exporting);
  const { apply, setSelection } = useStore.getState();
  const [nodes, setNodes, onNodesChange] = useNodesState<AnyNode>([]);
  const { screenToFlowPosition, flowToScreenPosition, getNodes } = useReactFlow();
  const area = useRef<HTMLDivElement>(null);
  // Where the canvas looks, and which blocks React Flow is given (see editor/useViewport.ts).
  const { controls, big, view, win, shown, scheduleView } = useViewport(area, project);
  // The card over a block: it comes after the pointer has rested on the block, and it stays while
  // the pointer travels onto it.
  const { tip, setTip, busy, hideTip, hideTipLater, holdTip, showTip } = useTip(area);
  // What lies inside a page that is being dragged: it is carried along (see onNodeDrag).
  const carry = useRef<Carry | null>(null);
  // The Rust core owns the model; nodes follow it (see editor/sync.ts).
  useEffect(() => {
    if (!project) return;
    // After a paste / add the new blocks become the selection.
    const pending = useStore.getState().pendingSelect;
    if (pending !== null) useStore.setState({ pendingSelect: null });
    setNodes((prev) =>
      syncNodes(prev, {
        project: shown ?? project,
        result,
        findings,
        formulaErrors,
        stale,
        timeline: timelineData,
        transient,
        pending,
        activeScenario,
      })
    );
  }, [
    project,
    shown,
    result,
    findings,
    formulaErrors,
    stale,
    timelineData,
    transient,
    activeScenario,
    setNodes,
  ]);

  // Edges are local state too, so that React Flow can keep them selected (needed to delete a wire).
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>([]);
  useEffect(() => {
    setEdges((prev) => syncEdges(prev, shown));
  }, [shown, setEdges]);
  const geometry = useWireGeometry(edges);

  useMcpBenchmark(controls);
  useMcpView(controls, area, setTip);

  // The one way the selection of the canvas changes (see editor/pick.ts).
  const pickOnCanvas = useCallback((p: Pick) => {
    setNodes((ns) => pick(ns, [], { ...p, edges: new Set() }).nodes);
    setEdges((es) => pick([], es, { ...p, nodes: new Set() }).edges);
  }, [setNodes, setEdges]);

  // The selection rectangle dragged on empty canvas (see editor/useMarquee.ts).
  const { marquee, handlers: marqueeHandlers } = useMarquee({
    area,
    pointsOf: (id) => geometry.points.get(id),
    toScreen: flowToScreenPosition,
    pick: pickOnCanvas,
  });

  // Services for the rest of the app: where is the middle of the view, show this block.
  useEffect(() => {
    useStore.setState({
      canvas: {
        center: () => {
          const r = area.current?.getBoundingClientRect();
          return screenToFlowPosition({
            x: r ? r.left + r.width / 2 : 400,
            y: r ? r.top + r.height / 2 : 300,
          });
        },
        select: (ids) => pickOnCanvas({ nodes: new Set(ids), edges: new Set() }),
        selectWire: (id, add) =>
          pickOnCanvas({ nodes: new Set(), edges: new Set([id]), add }),
        canExport: () => !controls.isBig(),
        renderImage: (request) =>
          renderSchematic(request, {
            canvasArea: area.current,
            nodes: getNodes(),
            setExporting: useStore.getState().setExporting,
          }),
        selectAll: () => pickOnCanvas({ nodes: "all", edges: "all" }),
        focus: controls.focus,
      },
    });
    return () => useStore.setState({ canvas: null });
  }, [controls, screenToFlowPosition, pickOnCanvas, getNodes]);

  const onConnect = useCallback(
    (c: Connection) => {
      if (!c.sourceHandle || !c.targetHandle) return;
      void apply({
        Connect: {
          wire: {
            id: crypto.randomUUID(),
            from: { block: c.source, port: c.sourceHandle },
            to: { block: c.target, port: c.targetHandle },
          },
        },
      });
    },
    [apply],
  );

  /** The wire under a screen point, with the point of it nearest to the pointer (screen coordinates). */
  const wireAt = useCallback((x: number, y: number) => {
    const g = document.elementsFromPoint(x, y)
      .map((el) => el.closest(".react-flow__edge"))
      .find((el) => el !== null && el !== undefined);
    const id = g?.getAttribute("data-id");
    const wire = project?.wires.find((w) => w.id === id);
    const corners = wire && geometry.points.get(wire.id);
    if (!wire || !corners) return null;
    return {
      wire,
      near: nearestOnPolyline(corners.map(flowToScreenPosition), { x, y }),
    };
  }, [project, geometry, flowToScreenPosition]);

  /** A wire is split at the point, and a junction put there. */
  const addJunction = useCallback(
    (x: number, y: number, dragged?: DraggedPort) => {
      const hit = wireAt(x, y);
      if (!hit) return false;
      const centre = screenToFlowPosition(hit.near);
      const corner = junctionCorner(centre, style.grid.gap);
      log("junction", { dragged: dragged !== undefined });
      // The core builds the edit (the junction block and the wires around it).
      void ipc.planSplitWire(hit.wire.id, corner, dragged ?? null)
        .then((op) => apply(op))
        .catch((e) => useStore.setState({ error: String(e) }));
      return true;
    },
    [wireAt, screenToFlowPosition, style.grid.gap, apply],
  );

  // A connection let go over a wire (not over a port) joins that wire at a new junction.
  const onConnectEnd = useCallback(
    (event: MouseEvent | TouchEvent, state: FinalConnectionState) => {
      if (state.isValid || !state.fromHandle || !state.fromNode) return;
      const at = "changedTouches" in event ? event.changedTouches[0] : event;
      addJunction(at.clientX, at.clientY, {
        block: state.fromNode.id,
        port: state.fromHandle.id ?? "",
        side: state.fromHandle.type,
      });
    },
    [addJunction],
  );

  const onSelectionChange = useCallback(
    ({ nodes: n, edges: e }: OnSelectionChangeParams) => {
      log("select", { nodes: n.length, edges: e.length });
      setSelection(
        n.map((x) => x.id),
        e.map((x) => x.id),
      );
    },
    [setSelection],
  );

  return (
    <div
      className="canvas-area"
      ref={area}
      {...marqueeHandlers}
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes(COMPONENT_MIME)) e.preventDefault();
      }}
      onDrop={(e) => {
        const raw = e.dataTransfer.getData(COMPONENT_MIME);
        if (!raw) return;
        e.preventDefault();
        const { id, version } = JSON.parse(raw) as {
          id: string;
          version: number;
        };
        // The block's top-left corner is where it lands; centre it under the pointer instead.
        const at = screenToFlowPosition({ x: e.clientX, y: e.clientY });
        void useStore
          .getState()
          .addComponent(id, version, { x: at.x - 70, y: at.y - 30 });
      }}
    >
      <WireGeometryContext.Provider value={geometry}>
        <ReactFlow
          className={styleClasses(style)}
          style={styleVars(style)}
          // Drawing 1000 blocks and wires at once is what makes panning heavy: draw what is in view.
          onlyRenderVisibleElements={!exporting}
          snapToGrid
          snapGrid={[style.grid.gap, style.grid.gap]}
          nodes={nodes}
          edges={edges}
          nodeTypes={nodeTypes}
          edgeTypes={edgeTypes}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          onConnect={onConnect}
          onConnectEnd={onConnectEnd}
          onEdgeDoubleClick={(e) => addJunction(e.clientX, e.clientY)}
          // Every dragged node is saved (a selection moves together); the core mirrors the move of
          // a block in a group into its clones, unless the whole group is moved.
          onNodeDrag={(_, node) => {
            const c = carry.current;
            if (!c || node.type !== "page") return;
            const to = new Map(
              carriedPositions(c, node.position).map((m) => [m.id, m.pos]),
            );
            setNodes((prev) =>
              prev.map((n) => {
                const pos = to.get(n.id);
                return pos ? { ...n, position: pos } : n;
              })
            );
          }}
          onNodeDragStop={(_, node, dragged) => {
            busy.current = false;
            const c = carry.current;
            carry.current = null;
            if (c && node.type === "page") {
              const ops = [
                { MoveBlock: { id: node.id, pos: node.position } },
                ...carriedPositions(c, node.position).map((m) => ({
                  MoveBlock: m,
                })),
              ];
              log("node-drag-stop", { nodes: ops.length, page: true });
              void apply({ Batch: { ops } });
              return;
            }
            const moved = dragged.length > 0 ? dragged : [node];
            log("node-drag-stop", { nodes: moved.length });
            const ops = moved.map((n) => ({
              MoveBlock: { id: n.id, pos: n.position },
            }));
            void apply(ops.length === 1 ? ops[0] : { Batch: { ops } });
          }}
          onSelectionChange={onSelectionChange}
          // `event` is null for programmatic moves (fitView); only the user's own pan / zoom counts.
          onNodeMouseEnter={(e, node) => {
            if (node.type === "block") showTip(e, node.id);
          }}
          onNodeMouseLeave={hideTipLater}
          onMove={(_, v) => {
            scheduleView(v);
            if (tip) hideTip();
          }}
          onMoveStart={(event) => {
            busy.current = true;
            hideTip();
            if (event) controls.takeOver();
            log("move-start", { user: !!event });
          }}
          onMoveEnd={(event) => {
            busy.current = false;
            log("move-end", { user: !!event });
          }}
          onNodeDragStart={(_, node, dragged) => {
            busy.current = true;
            hideTip();
            if (node.type === "page") {
              // Everything whose middle is on the sheet goes with it.
              const all = getNodes();
              const ids = new Set(insidePage(
                {
                  id: node.id,
                  x: node.position.x,
                  y: node.position.y,
                  w: node.width ?? 0,
                  h: node.height ?? 0,
                },
                all.map((n) => ({
                  id: n.id,
                  type: n.type,
                  x: n.position.x,
                  y: n.position.y,
                  w: n.measured?.width ?? n.width ?? 160,
                  h: n.measured?.height ?? n.height ?? 80,
                })),
              ));
              carry.current = {
                from: { ...node.position },
                items: all.filter((n) => ids.has(n.id)).map((n) => ({
                  id: n.id,
                  at: { ...n.position },
                })),
              };
            }
            log("node-drag-start", { nodes: Math.max(dragged.length, 1) });
          }}
          colorMode={dark ? "dark" : "light"}
          deleteKeyCode={null}
          // The left button draws the selection rectangle (see above); middle / right / Space pan.
          panOnDrag={[1, 2]}
          panActivationKeyCode="Space"
          selectionKeyCode={null}
          minZoom={big ? 0.005 : 0.02}
          fitView
          fitViewOptions={{ padding: 0.12, maxZoom: 1 }}
        >
          {style.grid.show && style.grid.pattern !== "none" && (
            <Background
              variant={style.grid.pattern === "lines"
                ? BackgroundVariant.Lines
                : style.grid.pattern === "cross"
                ? BackgroundVariant.Cross
                : BackgroundVariant.Dots}
              gap={style.grid.gap}
              size={style.grid.pattern === "cross"
                ? style.grid.size * 4
                : style.grid.size}
              lineWidth={style.grid.size}
            />
          )}
          <Controls
            showInteractive={false}
            onFitView={controls.release}
          />
          {showMinimap && (project?.blocks.length ?? 0) > 12 && !big && (
            <MiniMap pannable zoomable />
          )}
          {project && (
            <GroupFrames
              project={shown ?? project}
              nodes={nodes}
              onSelect={(groupId) => {
                const ids = new Set(
                  project.blocks.filter((b) => b.group === groupId).map((b) =>
                    b.id
                  ),
                );
                setNodes((prev) =>
                  prev.map((n) => ({ ...n, selected: ids.has(n.id) }))
                );
              }}
              onRename={(groupId, name) => {
                void useStore.getState().renameGroup(groupId, name);
              }}
              step={style.grid.gap}
              onMove={(places, done) => {
                const at = new Map(places.map((p) => [p.id, p.pos]));
                setNodes((prev) =>
                  prev.map((n) => {
                    const pos = at.get(n.id);
                    return pos ? { ...n, position: pos } : n;
                  })
                );
                if (done) {
                  const ops = places.map((p) => ({
                    MoveBlock: { id: p.id, pos: p.pos },
                  }));
                  if (ops.length > 0) {
                    void apply(ops.length === 1 ? ops[0] : { Batch: { ops } });
                  }
                }
              }}
            />
          )}
        </ReactFlow>
      </WireGeometryContext.Provider>
      {tip && (
        <BlockTip
          at={tip}
          onEnter={holdTip}
          onLeave={hideTipLater}
        />
      )}
      {big && project && win?.overview && (
        <Overview
          project={project}
          view={view}
          result={result}
          inView={win.inView}
        />
      )}
      {marquee && area.current && (() => {
        const o = area.current.getBoundingClientRect();
        return (
          <div
            className="marquee"
            style={{
              left: marquee.left - o.left,
              top: marquee.top - o.top,
              width: marquee.right - marquee.left,
              height: marquee.bottom - marquee.top,
            }}
          />
        );
      })()}
    </div>
  );
}

export default function Editor() {
  return (
    <ReactFlowProvider>
      <Canvas />
    </ReactFlowProvider>
  );
}
