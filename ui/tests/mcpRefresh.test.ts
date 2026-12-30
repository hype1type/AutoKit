import { describe, expect, it } from 'vitest'
import { mcpEventMatchesHarness, mcpEventMatchesProject } from '../src/composables/useMcpRefresh'

describe('MCP 变更通知匹配', () => {
  it('全局数据（无 projectId）对所有项目生效', () => {
    expect(mcpEventMatchesProject({ scope: 'connector_library' }, 'p-1')).toBe(true)
  })
  it('项目级变更只匹配当前项目', () => {
    expect(mcpEventMatchesProject({ scope: 'device', projectId: 'p-1' }, 'p-1')).toBe(true)
    expect(mcpEventMatchesProject({ scope: 'device', projectId: 'p-2' }, 'p-1')).toBe(false)
  })
  it('线束级变更同时匹配项目与线束；新建 / 全局变更无 harnessId 时按项目匹配', () => {
    const ev = { scope: 'harness', projectId: 'p-1', harnessId: 'h-1' }
    expect(mcpEventMatchesHarness(ev, 'p-1', 'h-1')).toBe(true)
    expect(mcpEventMatchesHarness(ev, 'p-1', 'h-2')).toBe(false)
    expect(mcpEventMatchesHarness(ev, 'p-2', 'h-1')).toBe(false)
    expect(mcpEventMatchesHarness({ scope: 'harness', projectId: 'p-1' }, 'p-1', 'h-2')).toBe(true)
  })
})
