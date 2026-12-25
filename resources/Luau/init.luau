-- Script Runner GUI (Modernized & Overflow-Fixed)
assert(setthreadcapabilities(), "Stride failed to initialize internal capabilities")
setthreadcapabilities = nil

local Players = game:GetService("Players")
local UserInputService = game:GetService("UserInputService")
local player = Players.LocalPlayer
local playerGui = player:WaitForChild("PlayerGui")

-- Remove existing GUI if it exists
local oldGui = playerGui:FindFirstChild("ScriptRunnerGUI")
if oldGui then oldGui:Destroy() end

-- Create the ScreenGui
local screenGui = Instance.new("ScreenGui")
screenGui.Name = "ScriptRunnerGUI"
screenGui.ResetOnSpawn = false
screenGui.ZIndexBehavior = Enum.ZIndexBehavior.Sibling
screenGui.Parent = playerGui

-- Main Frame
local frame = Instance.new("Frame")
frame.Name = "MainFrame"
frame.Size = UDim2.new(0, 560, 0, 420)
frame.Position = UDim2.new(0.5, -280, 0.5, -210)
frame.BackgroundColor3 = Color3.fromRGB(22, 24, 29)
frame.BorderSizePixel = 0
frame.ClipsDescendants = true
frame.Parent = screenGui

local mainCorner = Instance.new("UICorner")
mainCorner.CornerRadius = UDim.new(0, 10)
mainCorner.Parent = frame

local mainStroke = Instance.new("UIStroke")
mainStroke.Color = Color3.fromRGB(48, 53, 65)
mainStroke.Thickness = 1
mainStroke.Parent = frame

-- Title Bar
local titleBar = Instance.new("Frame")
titleBar.Name = "TitleBar"
titleBar.Size = UDim2.new(1, 0, 0, 38)
titleBar.BackgroundColor3 = Color3.fromRGB(30, 33, 40)
titleBar.BorderSizePixel = 0
titleBar.Parent = frame

local titleBarCorner = Instance.new("UICorner")
titleBarCorner.CornerRadius = UDim.new(0, 10)
titleBarCorner.Parent = titleBar

-- Cover bottom rounded corners of title bar so it sits flush
local titleBarCover = Instance.new("Frame")
titleBarCover.Size = UDim2.new(1, 0, 0, 10)
titleBarCover.Position = UDim2.new(0, 0, 1, -10)
titleBarCover.BackgroundColor3 = Color3.fromRGB(30, 33, 40)
titleBarCover.BorderSizePixel = 0
titleBarCover.Parent = titleBar

-- Accent dot / icon
local accentDot = Instance.new("Frame")
accentDot.Size = UDim2.new(0, 8, 0, 8)
accentDot.Position = UDim2.new(0, 14, 0.5, -4)
accentDot.BackgroundColor3 = Color3.fromRGB(88, 166, 255)
accentDot.BorderSizePixel = 0
accentDot.Parent = titleBar

local dotCorner = Instance.new("UICorner")
dotCorner.CornerRadius = UDim.new(1, 0)
dotCorner.Parent = accentDot

-- Title Label
local title = Instance.new("TextLabel")
title.Size = UDim2.new(1, -100, 1, 0)
title.Position = UDim2.new(0, 30, 0, 0)
title.BackgroundTransparency = 1
title.Text = "Luau Script Runner"
title.TextColor3 = Color3.fromRGB(235, 240, 245)
title.TextXAlignment = Enum.TextXAlignment.Left
title.Font = Enum.Font.GothamBold
title.TextSize = 14
title.Parent = titleBar

-- Luau Badge
local badge = Instance.new("TextLabel")
badge.Size = UDim2.new(0, 48, 0, 20)
badge.Position = UDim2.new(1, -86, 0.5, -10)
badge.BackgroundColor3 = Color3.fromRGB(45, 50, 62)
badge.Text = "Luau"
badge.TextColor3 = Color3.fromRGB(150, 170, 200)
badge.Font = Enum.Font.GothamBold
badge.TextSize = 11
badge.BorderSizePixel = 0
badge.Parent = titleBar

local badgeCorner = Instance.new("UICorner")
badgeCorner.CornerRadius = UDim.new(0, 4)
badgeCorner.Parent = badge

-- Close Button
local closeButton = Instance.new("TextButton")
closeButton.Size = UDim2.new(0, 28, 0, 28)
closeButton.Position = UDim2.new(1, -34, 0.5, -14)
closeButton.BackgroundColor3 = Color3.fromRGB(30, 33, 40)
closeButton.Text = "✕"
closeButton.TextColor3 = Color3.fromRGB(180, 185, 195)
closeButton.Font = Enum.Font.GothamBold
closeButton.TextSize = 14
closeButton.BorderSizePixel = 0
closeButton.AutoButtonColor = false
closeButton.Parent = titleBar

local closeCorner = Instance.new("UICorner")
closeCorner.CornerRadius = UDim.new(0, 6)
closeCorner.Parent = closeButton

closeButton.MouseEnter:Connect(function()
	closeButton.BackgroundColor3 = Color3.fromRGB(200, 60, 60)
	closeButton.TextColor3 = Color3.fromRGB(255, 255, 255)
end)
closeButton.MouseLeave:Connect(function()
	closeButton.BackgroundColor3 = Color3.fromRGB(30, 33, 40)
	closeButton.TextColor3 = Color3.fromRGB(180, 185, 195)
end)
closeButton.MouseButton1Click:Connect(function()
	screenGui:Destroy()
end)

-- Smooth Dragging Functionality
local dragging = false
local dragStart, startPos

titleBar.InputBegan:Connect(function(input)
	if input.UserInputType == Enum.UserInputType.MouseButton1 or input.UserInputType == Enum.UserInputType.Touch then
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

UserInputService.InputChanged:Connect(function(input)
	if dragging and (input.UserInputType == Enum.UserInputType.MouseMovement or input.UserInputType == Enum.UserInputType.Touch) then
		local delta = input.Position - dragStart
		frame.Position = UDim2.new(
			startPos.X.Scale, startPos.X.Offset + delta.X,
			startPos.Y.Scale, startPos.Y.Offset + delta.Y
		)
	end
end)

-- Editor Container (ScrollingFrame prevents overflow)
local editorFrame = Instance.new("ScrollingFrame")
editorFrame.Name = "EditorFrame"
editorFrame.Size = UDim2.new(1, -24, 1, -108)
editorFrame.Position = UDim2.new(0, 12, 0, 48)
editorFrame.BackgroundColor3 = Color3.fromRGB(13, 15, 19)
editorFrame.BorderSizePixel = 0
editorFrame.ClipsDescendants = true
editorFrame.CanvasSize = UDim2.new(0, 0, 0, 0)
editorFrame.AutomaticCanvasSize = Enum.AutomaticSize.Y
editorFrame.ScrollBarThickness = 6
editorFrame.ScrollBarImageColor3 = Color3.fromRGB(75, 82, 98)
editorFrame.Parent = frame

local editorCorner = Instance.new("UICorner")
editorCorner.CornerRadius = UDim.new(0, 8)
editorCorner.Parent = editorFrame

local editorStroke = Instance.new("UIStroke")
editorStroke.Color = Color3.fromRGB(42, 47, 58)
editorStroke.Thickness = 1
editorStroke.Parent = editorFrame

local editorPadding = Instance.new("UIPadding")
editorPadding.PaddingLeft = UDim.new(0, 12)
editorPadding.PaddingRight = UDim.new(0, 12)
editorPadding.PaddingTop = UDim.new(0, 10)
editorPadding.PaddingBottom = UDim.new(0, 10)
editorPadding.Parent = editorFrame

-- Code TextBox
local codeBox = Instance.new("TextBox")
codeBox.Name = "CodeBox"
codeBox.Size = UDim2.new(1, -10, 0, 20)
codeBox.AutomaticSize = Enum.AutomaticSize.Y
codeBox.BackgroundTransparency = 1
codeBox.TextColor3 = Color3.fromRGB(220, 225, 235)
codeBox.PlaceholderText = "-- Type Luau code here..."
codeBox.PlaceholderColor3 = Color3.fromRGB(100, 108, 125)
codeBox.Text = ""
codeBox.MultiLine = true
codeBox.TextWrapped = true
codeBox.ClearTextOnFocus = false
codeBox.TextXAlignment = Enum.TextXAlignment.Left
codeBox.TextYAlignment = Enum.TextYAlignment.Top
codeBox.Font = Enum.Font.RobotoMono
codeBox.TextSize = 14
codeBox.BorderSizePixel = 0
codeBox.ClipsDescendants = true
codeBox.Parent = editorFrame

-- Ensure minimum clickable height even when empty
local codeSizeConstraint = Instance.new("UISizeConstraint")
codeSizeConstraint.MinSize = Vector2.new(100, 140)
codeSizeConstraint.Parent = codeBox

-- Focus textbox when clicking anywhere inside the editor background
editorFrame.InputBegan:Connect(function(input)
	if input.UserInputType == Enum.UserInputType.MouseButton1 or input.UserInputType == Enum.UserInputType.Touch then
		codeBox:CaptureFocus()
	end
end)

-- Bottom Bar Controls
local function createButton(name, text, bgColor, hoverColor, pressColor, posX, width)
	local btn = Instance.new("TextButton")
	btn.Name = name
	btn.Size = UDim2.new(0, width, 0, 38)
	btn.Position = UDim2.new(0, posX, 1, -50)
	btn.BackgroundColor3 = bgColor
	btn.TextColor3 = Color3.fromRGB(255, 255, 255)
	btn.Text = text
	btn.Font = Enum.Font.GothamBold
	btn.TextSize = 13
	btn.BorderSizePixel = 0
	btn.AutoButtonColor = false
	btn.Parent = frame

	local corner = Instance.new("UICorner")
	corner.CornerRadius = UDim.new(0, 6)
	corner.Parent = btn

	btn.MouseEnter:Connect(function()
		btn.BackgroundColor3 = hoverColor
	end)
	btn.MouseLeave:Connect(function()
		btn.BackgroundColor3 = bgColor
	end)
	btn.MouseButton1Down:Connect(function()
		btn.BackgroundColor3 = pressColor
	end)
	btn.MouseButton1Up:Connect(function()
		btn.BackgroundColor3 = hoverColor
	end)

	return btn
end

-- Run Button
local runButton = createButton(
	"RunButton",
	"▶  Run Script",
	Color3.fromRGB(46, 160, 67),
	Color3.fromRGB(56, 180, 77),
	Color3.fromRGB(36, 140, 57),
	12,
	130
)

-- Clear Button
local clearButton = createButton(
	"ClearButton",
	"Clear",
	Color3.fromRGB(165, 50, 50),
	Color3.fromRGB(190, 60, 60),
	Color3.fromRGB(140, 40, 40),
152,
	90
)

-- Status Pill/Label
local statusLabel = Instance.new("TextLabel")
statusLabel.Name = "StatusLabel"
statusLabel.Size = UDim2.new(1, -256, 0, 38)
statusLabel.Position = UDim2.new(0, 256, 1, -50)
statusLabel.BackgroundTransparency = 1
statusLabel.Text = "● Ready"
statusLabel.TextColor3 = Color3.fromRGB(140, 150, 165)
statusLabel.Font = Enum.Font.GothamMedium
statusLabel.TextSize = 13
statusLabel.TextXAlignment = Enum.TextXAlignment.Right
statusLabel.Parent = frame

-- Run button logic
runButton.MouseButton1Click:Connect(function()
	local code = codeBox.Text
	if code:match("^%s*$") then
		statusLabel.Text = "● No code to run"
		statusLabel.TextColor3 = Color3.fromRGB(255, 190, 90)
		return
	end

	local fn, err = loadstring(code)
	if not fn then
		statusLabel.Text = "● Syntax error"
		statusLabel.TextColor3 = Color3.fromRGB(255, 100, 100)
		statusLabel.Text = "● Error: " .. tostring(err)
		warn("[ScriptRunner] Load error: " .. tostring(err))
		return
	end

	local success, runErr = pcall(fn)
	if success then
		statusLabel.Text = "● Executed successfully"
		statusLabel.TextColor3 = Color3.fromRGB(100, 230, 120)
	else
		statusLabel.Text = "● Runtime error: " .. tostring(runErr)
		statusLabel.TextColor3 = Color3.fromRGB(255, 100, 100)
		warn("[ScriptRunner] Runtime error: " .. tostring(runErr))
	end
end)

-- Clear button logic
clearButton.MouseButton1Click:Connect(function()
	codeBox.Text = ""
	editorFrame.CanvasPosition = Vector2.new(0, 0)
	statusLabel.Text = "● Cleared"
	statusLabel.TextColor3 = Color3.fromRGB(140, 150, 165)
end)