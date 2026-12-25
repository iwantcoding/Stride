-- Script Runner GUI
local Players = game:GetService("Players")
local player = Players.LocalPlayer
local playerGui = player:WaitForChild("PlayerGui")

-- Remove existing GUI if it exists
local oldGui = playerGui:FindFirstChild("ScriptRunnerGUI")
if oldGui then oldGui:Destroy() end

-- Create the ScreenGui
local screenGui = Instance.new("ScreenGui")
screenGui.Name = "ScriptRunnerGUI"
screenGui.ResetOnSpawn = false
screenGui.Parent = playerGui

-- Main Frame
local frame = Instance.new("Frame")
frame.Size = UDim2.new(0, 500, 0, 400)
frame.Position = UDim2.new(0.5, -250, 0.5, -200)
frame.BackgroundColor3 = Color3.fromRGB(30, 30, 30)
frame.BorderSizePixel = 0
frame.Parent = screenGui

-- Title Bar
local titleBar = Instance.new("Frame")
titleBar.Size = UDim2.new(1, 0, 0, 30)
titleBar.BackgroundColor3 = Color3.fromRGB(45, 45, 45)
titleBar.BorderSizePixel = 0
titleBar.Parent = frame

local title = Instance.new("TextLabel")
title.Size = UDim2.new(1, -10, 1, 0)
title.Position = UDim2.new(0, 10, 0, 0)
title.BackgroundTransparency = 1
title.Text = "Luau Script Runner"
title.TextColor3 = Color3.fromRGB(255, 255, 255)
title.TextXAlignment = Enum.TextXAlignment.Left
title.Font = Enum.Font.GothamBold
title.TextSize = 14
title.Parent = titleBar

-- Draggable functionality
local dragging, dragStart, startPos
titleBar.InputBegan:Connect(function(input)
	if input.UserInputType == Enum.UserInputType.MouseButton1 then
		dragging = true
		dragStart = input.Position
		startPos = frame.Position
		input.Changed:Connect(function()
			if input.UserInputState == Enum.UserInputState.End then
				dragging = false
			end
		end)
	end
end)

titleBar.InputChanged:Connect(function(input)
	if input.UserInputType == Enum.UserInputType.MouseMovement then
		if dragging then
			local delta = input.Position - dragStart
			frame.Position = UDim2.new(
				startPos.X.Scale, startPos.X.Offset + delta.X,
				startPos.Y.Scale, startPos.Y.Offset + delta.Y
			)
		end
	end
end)

-- Code TextBox (multiline)
local codeBox = Instance.new("TextBox")
codeBox.Size = UDim2.new(1, -20, 1, -100)
codeBox.Position = UDim2.new(0, 10, 0, 40)
codeBox.BackgroundColor3 = Color3.fromRGB(20, 20, 20)
codeBox.TextColor3 = Color3.fromRGB(220, 220, 220)
codeBox.PlaceholderText = "Type Luau code here..."
codeBox.PlaceholderColor3 = Color3.fromRGB(120, 120, 120)
codeBox.Text = ""
codeBox.MultiLine = true
codeBox.ClearTextOnFocus = false
codeBox.TextXAlignment = Enum.TextXAlignment.Left
codeBox.TextYAlignment = Enum.TextYAlignment.Top
codeBox.Font = Enum.Font.Code
codeBox.TextSize = 14
codeBox.TextWrapped = false
codeBox.BorderSizePixel = 0
codeBox.Parent = frame

-- Padding for textbox
local padding = Instance.new("UIPadding")
padding.PaddingLeft = UDim.new(0, 8)
padding.PaddingRight = UDim.new(0, 8)
padding.PaddingTop = UDim.new(0, 8)
padding.PaddingBottom = UDim.new(0, 8)
padding.Parent = codeBox

-- Run Button
local runButton = Instance.new("TextButton")
runButton.Size = UDim2.new(0, 120, 0, 40)
runButton.Position = UDim2.new(0, 10, 1, -50)
runButton.BackgroundColor3 = Color3.fromRGB(50, 150, 50)
runButton.TextColor3 = Color3.fromRGB(255, 255, 255)
runButton.Text = "Run Script"
runButton.Font = Enum.Font.GothamBold
runButton.TextSize = 14
runButton.BorderSizePixel = 0
runButton.Parent = frame

local buttonCorner = Instance.new("UICorner")
buttonCorner.CornerRadius = UDim.new(0, 6)
buttonCorner.Parent = runButton

-- Clear Button
local clearButton = Instance.new("TextButton")
clearButton.Size = UDim2.new(0, 120, 0, 40)
clearButton.Position = UDim2.new(0, 140, 1, -50)
clearButton.BackgroundColor3 = Color3.fromRGB(150, 50, 50)
clearButton.TextColor3 = Color3.fromRGB(255, 255, 255)
clearButton.Text = "Clear"
clearButton.Font = Enum.Font.GothamBold
clearButton.TextSize = 14
clearButton.BorderSizePixel = 0
clearButton.Parent = frame

local clearCorner = Instance.new("UICorner")
clearCorner.CornerRadius = UDim.new(0, 6)
clearCorner.Parent = clearButton

-- Status Label
local statusLabel = Instance.new("TextLabel")
statusLabel.Size = UDim2.new(1, -280, 0, 40)
statusLabel.Position = UDim2.new(0, 270, 1, -50)
statusLabel.BackgroundTransparency = 1
statusLabel.Text = "Ready"
statusLabel.TextColor3 = Color3.fromRGB(180, 180, 180)
statusLabel.Font = Enum.Font.Gotham
statusLabel.TextSize = 13
statusLabel.TextXAlignment = Enum.TextXAlignment.Left
statusLabel.Parent = frame

-- Run button logic
runButton.MouseButton1Click:Connect(function()
	local code = codeBox.Text
	if code == "" then
		statusLabel.Text = "No code to run"
		statusLabel.TextColor3 = Color3.fromRGB(255, 200, 100)
		return
	end

	local fn, err = loadstring(code)
	if not fn then
		statusLabel.Text = "Syntax error: " .. tostring(err)
		statusLabel.TextColor3 = Color3.fromRGB(255, 100, 100)
		warn("[ScriptRunner] Load error: " .. tostring(err))
		return
	end

	local success, runErr = pcall(fn)
	if success then
		statusLabel.Text = "Executed successfully"
		statusLabel.TextColor3 = Color3.fromRGB(100, 255, 100)
	else
		statusLabel.Text = "Runtime error: " .. tostring(runErr)
		statusLabel.TextColor3 = Color3.fromRGB(255, 100, 100)
		warn("[ScriptRunner] Runtime error: " .. tostring(runErr))
	end
end)

-- Clear button logic
clearButton.MouseButton1Click:Connect(function()
	codeBox.Text = ""
	statusLabel.Text = "Cleared"
	statusLabel.TextColor3 = Color3.fromRGB(180, 180, 180)
end)