/* tslint:disable */
/* eslint-disable */

export function keys(held: number, stop: boolean): void;

export function launch(canvas: HTMLCanvasElement): Promise<void>;

export function load_asset(bytes: Uint8Array | number[], name: string): void;

export function load_game(data: Uint8Array | number[]): void;

export function load_project(data: Uint8Array | number[]): void;

export function load_source(text: string): void;

export function new_project(kind: string): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly keys: (a: number, b: number) => void;
    readonly launch: (a: any) => any;
    readonly load_asset: (a: number, b: number, c: number, d: number) => void;
    readonly load_game: (a: number, b: number) => [number, number];
    readonly load_project: (a: number, b: number) => [number, number];
    readonly load_source: (a: number, b: number) => void;
    readonly new_project: (a: number, b: number) => [number, number];
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke___js_sys_540da7aa6548e2c3___Function_fn_wasm_bindgen_5250fd6ed7aeca90___JsValue_____wasm_bindgen_5250fd6ed7aeca90___sys__Undefined___js_sys_540da7aa6548e2c3___Function_fn_wasm_bindgen_5250fd6ed7aeca90___JsValue_____wasm_bindgen_5250fd6ed7aeca90___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke___wasm_bindgen_5250fd6ed7aeca90___JsValue__core_6a51abefd5362b2___result__Result_____wasm_bindgen_5250fd6ed7aeca90___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke___core_6a51abefd5362b2___result__Result_____wasm_bindgen_5250fd6ed7aeca90___JsValue___true_: (a: number, b: number) => [number, number];
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke___js_sys_540da7aa6548e2c3___Array______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke___js_sys_540da7aa6548e2c3___Array______true__11: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke___wasm_bindgen_5250fd6ed7aeca90___JsValue______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_5250fd6ed7aeca90___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
