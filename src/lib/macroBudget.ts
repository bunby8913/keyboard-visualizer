import type { MacroStep } from './types'

export function stepBytes(step: MacroStep, rawOf: (code: string) => number | undefined): number {
  if (step.type === 'text') return new TextEncoder().encode(step.text).length
  if (step.type === 'delay') return 4
  const raw = rawOf(step.code)
  return raw !== undefined && raw > 0xff ? 4 : 3
}

export function macroStepsBytes(steps: MacroStep[], rawOf: (code: string) => number | undefined): number {
  let total = 0
  for (const step of steps) total += stepBytes(step, rawOf)
  return total
}

export function macroBufferUsed(
  macros: MacroStep[][],
  rawOf: (code: string) => number | undefined,
): number {
  let total = 0
  for (const steps of macros) total += macroStepsBytes(steps, rawOf) + 1
  return total
}
