// Runtime emitted next to a --web command by Thorn.
export function run(module: WebAssembly.Module, input: string): Promise<{
  status: number; stdout: string; stderr: string;
}>;
