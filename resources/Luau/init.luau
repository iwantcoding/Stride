local Players = game:GetService("Players") or error("Players service is nil")
local UserInputService = game:GetService("UserInputService") or error("UserInputService is nil")
local RunService = game:GetService("RunService") or error("RunService is nil")

local Player = Players.LocalPlayer or error("Players.LocalPlayer is nil")

local Flying = false
local Speed = 50

local Character, Humanoid, RootPart
local Velocity, Gyro
local Connection

local function SetupCharacter()
    Character = Player.Character or Player.CharacterAdded:Wait()
    Humanoid = Character:WaitForChild("Humanoid")
    RootPart = Character:WaitForChild("HumanoidRootPart")
end

SetupCharacter()

local GUI = Instance.new("ScreenGui")
GUI.Name = "FlyGui"
GUI.ResetOnSpawn = false

local Button = Instance.new("TextButton")
Button.Size = UDim2.fromOffset(130, 40)
Button.Position = UDim2.new(0.5, -65, 0.8, 0)
Button.BackgroundColor3 = Color3.fromRGB(35, 35, 35)
Button.TextColor3 = Color3.new(1, 1, 1)
Button.TextSize = 16
Button.Font = Enum.Font.GothamBold
Button.Text = "Fly: OFF"
Button.Parent = GUI

GUI.Parent = Player:WaitForChild("PlayerGui")

local function SetFlying(State)
    Flying = State
    Button.Text = Flying and "Fly: ON" or "Fly: OFF"
    Button.BackgroundColor3 = Flying
        and Color3.fromRGB(35, 150, 90)
        or Color3.fromRGB(35, 35, 35)

    if Connection then
        Connection:Disconnect()
        Connection = nil
    end

    if Velocity then Velocity:Destroy() Velocity = nil end
    if Gyro then Gyro:Destroy() Gyro = nil end

    if not Flying then
        if Humanoid then
            Humanoid.PlatformStand = false
        end
        return
    end

    SetupCharacter()

    Humanoid.PlatformStand = true

    Velocity = Instance.new("BodyVelocity")
    Velocity.MaxForce = Vector3.new(1e9, 1e9, 1e9)
    Velocity.Velocity = Vector3.zero
    Velocity.Parent = RootPart

    Gyro = Instance.new("BodyGyro")
    Gyro.MaxTorque = Vector3.new(1e9, 1e9, 1e9)
    Gyro.P = 9e4
    Gyro.CFrame = RootPart.CFrame
    Gyro.Parent = RootPart

    Connection = RunService.RenderStepped:Connect(function()
        local Camera = workspace.CurrentCamera
        local Direction = Vector3.zero

        if UserInputService:IsKeyDown(Enum.KeyCode.W) then
            Direction += Camera.CFrame.LookVector
        end
        if UserInputService:IsKeyDown(Enum.KeyCode.S) then
            Direction -= Camera.CFrame.LookVector
        end
        if UserInputService:IsKeyDown(Enum.KeyCode.A) then
            Direction -= Camera.CFrame.RightVector
        end
        if UserInputService:IsKeyDown(Enum.KeyCode.D) then
            Direction += Camera.CFrame.RightVector
        end
        if UserInputService:IsKeyDown(Enum.KeyCode.Space) then
            Direction += Vector3.yAxis
        end
        if UserInputService:IsKeyDown(Enum.KeyCode.LeftControl) then
            Direction -= Vector3.yAxis
        end

        if Direction.Magnitude > 0 then
            Direction = Direction.Unit
        end

        Velocity.Velocity = Direction * Speed
        Gyro.CFrame = Camera.CFrame
    end)
end

Button.MouseButton1Click:Connect(function()
    SetFlying(not Flying)
end)

Player.CharacterAdded:Connect(function()
    if Flying then
        task.wait(0.5)
        SetupCharacter()
        SetFlying(true)
    else
        SetupCharacter()
    end
end)
