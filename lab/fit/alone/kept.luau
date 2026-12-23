--@ job kept
--@ edit
local s = Instance.new("Script") s.Name = "NewStyle" s.RunContext = Enum.RunContext.Server s.Source = 'workspace:SetAttribute("newstyle", true)' s.Parent = workspace
--@ shot of=Workspace.NotThere try
--@ edit
return workspace.NewStyle.RunContext == Enum.RunContext.Server
--@ game players=0
--@ server
task.wait(1)
return workspace:GetAttribute("newstyle")
