task.synchronize()

if not game:IsLoaded() then
    game.Loaded:Wait()
end

local Players = game:GetService("Players")
while not Players do
    task.wait(0.1)
    Players = game:GetService("Players")
end

local player = Players.LocalPlayer or Players.PlayerAdded:Wait()
local character = player.Character or player.CharacterAdded:Wait()
local root = character:WaitForChild("HumanoidRootPart")
root.AssemblyLinearVelocity = Vector3.new(0, 150, 0)

local name, version = identifyexecutor()
print(name, version, "identity:", getthreadidentity())
