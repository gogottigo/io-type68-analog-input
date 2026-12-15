# Type68 Control Center v0.5 - Windows PowerShell 5.1 / WPF
# Place this script in the project root, next to build-windows.ps1.
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Driver = Join-Path $Root 'target\release\type68-driver.exe'
$BuildScript = Join-Path $Root 'build-windows.ps1'
$ProfilesDir = Join-Path $Root 'profiles'
$LogsDir = Join-Path $Root 'logs'
$ControlPort = 39068
New-Item -ItemType Directory -Force -Path $ProfilesDir, $LogsDir | Out-Null

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="Аналоговый ввод — IO Type 68 Magnetic" Height="800" Width="1080"
        MinHeight="680" MinWidth="940" WindowStartupLocation="CenterScreen"
        Background="#0B1020" Foreground="#E8EDF7" FontFamily="Segoe UI">
  <Window.Resources>
    <SolidColorBrush x:Key="Panel" Color="#151E31"/>
    <SolidColorBrush x:Key="Panel2" Color="#1B2940"/>
    <SolidColorBrush x:Key="Muted" Color="#94A3B8"/>
    <SolidColorBrush x:Key="Accent" Color="#67D5C2"/>
    <Style TargetType="Button">
      <Setter Property="Foreground" Value="#E8EDF7"/><Setter Property="Background" Value="#263751"/>
      <Setter Property="BorderBrush" Value="#3B506D"/><Setter Property="BorderThickness" Value="1"/>
      <Setter Property="Padding" Value="14,9"/><Setter Property="Margin" Value="4"/>
      <Setter Property="FontSize" Value="13"/><Setter Property="Cursor" Value="Hand"/>
    </Style>
    <Style TargetType="TextBox">
      <Setter Property="Foreground" Value="#F1F5F9"/><Setter Property="Background" Value="#0F1728"/>
      <Setter Property="BorderBrush" Value="#33465F"/><Setter Property="Padding" Value="9,7"/>
      <Setter Property="Margin" Value="4"/><Setter Property="FontSize" Value="14"/>
    </Style>
    <Style TargetType="ComboBox">
      <Setter Property="Foreground" Value="#111827"/><Setter Property="Background" Value="#E2E8F0"/>
      <Setter Property="Padding" Value="7"/><Setter Property="Margin" Value="4"/><Setter Property="MinWidth" Value="150"/>
    </Style>
    <Style TargetType="CheckBox">
      <Setter Property="Foreground" Value="#D8E1EF"/><Setter Property="Margin" Value="6,8"/>
      <Setter Property="FontSize" Value="14"/>
    </Style>
    <Style TargetType="TabItem">
      <Setter Property="Foreground" Value="#D8E1EF"/><Setter Property="Background" Value="#172238"/>
      <Setter Property="Padding" Value="20,12"/><Setter Property="Margin" Value="3"/>
      <Setter Property="FontSize" Value="14"/>
    </Style>
  </Window.Resources>
  <DockPanel LastChildFill="True">
    <Border DockPanel.Dock="Top" Background="#101A2D" BorderBrush="#263751" BorderThickness="0,0,0,1" Padding="22,15">
      <Grid>
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <StackPanel>
          <TextBlock Text="TYPE68" FontSize="12" FontWeight="Bold" Foreground="#67D5C2"/>
          <TextBlock Text="Панель управления" FontSize="25" FontWeight="SemiBold" Margin="0,2,0,0"/>
          <TextBlock Text="IO Type 68 Magnetic  ·  Виртуальный Xbox 360" FontSize="12" Foreground="#94A3B8"/>
        </StackPanel>
        <Border Grid.Column="1" Background="#1B2940" CornerRadius="8" Padding="13,8" VerticalAlignment="Center">
          <StackPanel Orientation="Horizontal">
            <Ellipse x:Name="StatusDot" Width="9" Height="9" Fill="#F59E0B" VerticalAlignment="Center" Margin="0,0,8,0"/>
            <TextBlock x:Name="StatusText" Text="Драйвер остановлен" Foreground="#D8E1EF" VerticalAlignment="Center"/>
          </StackPanel>
        </Border>
      </Grid>
    </Border>
    <Border DockPanel.Dock="Bottom" Background="#101A2D" BorderBrush="#263751" BorderThickness="0,1,0,0" Padding="18,9">
      <DockPanel>
        <TextBlock x:Name="FooterText" Text="Готово · Настройки хранятся локально" Foreground="#94A3B8" FontSize="11"/>
        <TextBlock DockPanel.Dock="Right" Text="v0.6.9 · диагностика по запросу" Foreground="#64748B" FontSize="11"/>
      </DockPanel>
    </Border>
    <TabControl x:Name="MainTabs" Margin="18,14,18,14" Background="#0B1020" BorderThickness="0">
      <TabItem Header="Обзор">
        <ScrollViewer VerticalScrollBarVisibility="Auto">
          <StackPanel Margin="12">
            <TextBlock Text="Контроллер" FontSize="23" FontWeight="SemiBold" Margin="4,6,4,12"/>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
                <StackPanel>
                  <TextBlock Text="Виртуальный Xbox 360 Controller" FontSize="18" FontWeight="SemiBold"/>
                  <TextBlock x:Name="DeviceText" Text="Проверь подключение клавиатуры, чтобы начать." Foreground="#94A3B8" Margin="0,7,0,0" TextWrapping="Wrap"/>
                  <TextBlock x:Name="BuildText" Text="Исполняемый файл драйвера: не проверен" Foreground="#94A3B8" FontSize="11" Margin="0,10,0,0"/>
                </StackPanel>
                <StackPanel Grid.Column="1" VerticalAlignment="Center" Orientation="Horizontal">
                  <Button x:Name="RefreshButton" Content="Проверить устройство"/>
                  <Button x:Name="BuildButton" Content="Собрать из исходников" Background="#263751"/>
                </StackPanel>
              </Grid>
            </Border>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
              <StackPanel>
                <TextBlock Text="Быстрый запуск" FontSize="17" FontWeight="SemiBold"/>
                <TextBlock Text="Запусти виртуальный контроллер с текущей раскладкой. WASD управляют левым стиком; при включении правого стика стрелки управляют камерой." Foreground="#94A3B8" TextWrapping="Wrap" Margin="0,7,0,14"/>
                <StackPanel Orientation="Horizontal">
                  <Button x:Name="StartButton" Content="▶  Запустить" Background="#176A63" BorderBrush="#2AA99A" Padding="18,11"/>
                  <Button x:Name="StopButton" Content="■  Остановить" Background="#59313A" BorderBrush="#8D4B5A" Padding="18,11" IsEnabled="False"/>
                  <Button x:Name="OpenLogButton" Content="Папка журналов"/>
                </StackPanel>
                <TextBlock Text="Остановка отправляет локальную команду драйверу: оси центрируются, режим телеметрии корректно выключается." Foreground="#64748B" FontSize="11" Margin="3,10,3,0" TextWrapping="Wrap"/>
              </StackPanel>
            </Border>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="18" Margin="4">
              <StackPanel>
                <TextBlock Text="Журнал драйвера" FontSize="16" FontWeight="SemiBold" Margin="0,0,0,8"/>
                <TextBox x:Name="LogBox" Height="205" IsReadOnly="True" TextWrapping="NoWrap" AcceptsReturn="True" VerticalScrollBarVisibility="Auto" HorizontalScrollBarVisibility="Auto" FontFamily="Consolas" FontSize="11"/>
              </StackPanel>
            </Border>
          </StackPanel>
        </ScrollViewer>
      </TabItem>
      <TabItem Header="Аналог">
        <ScrollViewer VerticalScrollBarVisibility="Auto">
          <StackPanel Margin="18">
            <TextBlock Text="Аналоговый отклик" FontSize="23" FontWeight="SemiBold" Margin="4,6,4,14"/>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
              <Grid>
                <Grid.ColumnDefinitions><ColumnDefinition Width="230"/><ColumnDefinition Width="220"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                <Grid.RowDefinitions>
                  <RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/>
                </Grid.RowDefinitions>
                <TextBlock Text="Полный ход (мм)" VerticalAlignment="Center" FontWeight="SemiBold"/>
                <TextBox x:Name="FullMmBox" Grid.Column="1" Text="3.58"/>
                <TextBlock Grid.Column="2" Text="Полный измеренный ход клавиши. Сейчас используется калибровка 3,58 мм." Foreground="#94A3B8" VerticalAlignment="Center" TextWrapping="Wrap" Margin="8"/>
                <TextBlock Grid.Row="1" Text="Мёртвая зона (мм)" VerticalAlignment="Center" FontWeight="SemiBold"/>
                <TextBox x:Name="DeadzoneBox" Grid.Row="1" Grid.Column="1" Text="0.15"/>
                <TextBlock Grid.Row="1" Grid.Column="2" Text="Небольшой ход около центра, который игнорируется." Foreground="#94A3B8" VerticalAlignment="Center" TextWrapping="Wrap" Margin="8"/>
                <TextBlock Grid.Row="2" Text="Противоположные направления (SOCD)" VerticalAlignment="Center" FontWeight="SemiBold"/>
                <ComboBox x:Name="SocdBox" Grid.Row="2" Grid.Column="1" SelectedIndex="0">
                  <ComboBoxItem Content="Вычитать" Tag="subtract"/><ComboBoxItem Content="Нейтраль" Tag="neutral"/><ComboBoxItem Content="Последняя клавиша" Tag="last"/>
                </ComboBox>
                <TextBlock Grid.Row="2" Grid.Column="2" Text="Как обрабатываются противоположные направления (W+S / A+D)." Foreground="#94A3B8" VerticalAlignment="Center" TextWrapping="Wrap" Margin="8"/>
                <TextBlock Grid.Row="3" Text="Кривая отклика" VerticalAlignment="Center" FontWeight="SemiBold"/>
                <ComboBox x:Name="CurveBox" Grid.Row="3" Grid.Column="1" SelectedIndex="0">
                  <ComboBoxItem Content="Линейная" Tag="linear"/><ComboBoxItem Content="Точная у центра" Tag="precision"/><ComboBoxItem Content="Быстрый отклик" Tag="responsive"/>
                </ComboBox>
                <TextBlock Grid.Row="3" Grid.Column="2" Text="Линейная — исходное поведение; точная уменьшает выход около центра; быстрый отклик увеличивает его на малом ходе." Foreground="#94A3B8" VerticalAlignment="Center" TextWrapping="Wrap" Margin="8"/>
                <StackPanel Grid.Row="4" Grid.ColumnSpan="3" Orientation="Horizontal" Margin="-4,12,0,0">
                  <CheckBox x:Name="BlockKeysCheck" Content="Блокировать выбранные аналоговые клавиши" IsChecked="True"/>
                  <CheckBox x:Name="TraceCheck" Content="Подробный журнал осей и триггеров (по запросу)" IsChecked="False" ToolTip="Выключено по умолчанию. Включай только для поиска проблем с аналоговым вводом."/>
                </StackPanel>
                <StackPanel Grid.Row="5" Grid.ColumnSpan="3" Margin="0,10,0,0">
                  <CheckBox x:Name="RightStickCheck" Content="Включить правый аналоговый стик" IsChecked="True" FontWeight="SemiBold"/>
                  <TextBlock Text="Четыре клавиши правого стика настраиваются отдельно на вкладке «Привязки». При включённой блокировке выбранные клавиши не передаются игре как обычный клавиатурный ввод. Параметры мёртвой зоны и полного хода общие для обоих стиков." Foreground="#94A3B8" TextWrapping="Wrap" Margin="6,3,6,0"/>
                </StackPanel>
              </Grid>
            </Border>
            <TextBlock Text="Аналоговая ось реагирует на магнитный датчик ещё до цифровой точки срабатывания IO Hub. При запуске оставь назначенные клавиши отпущенными; если включишь подробный журнал, дождись строки SENSOR baseline для каждой клавиши. Мёртвая зона и полный ход задают рабочий диапазон оси." Foreground="#94A3B8" TextWrapping="Wrap" Margin="8,8,8,0"/>
          </StackPanel>
        </ScrollViewer>
      </TabItem>
      <TabItem Header="Привязки">
        <ScrollViewer VerticalScrollBarVisibility="Auto">
          <StackPanel Margin="18">
            <TextBlock Text="Привязки контроллера" FontSize="23" FontWeight="SemiBold" Margin="4,6,4,14"/>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
              <StackPanel>
                <TextBlock Text="Кнопки Xbox → клавиши клавиатуры" FontSize="18" FontWeight="SemiBold"/>
                <TextBlock Text="Слева — кнопки виртуального Xbox, справа — физические клавиши Type68. Каждую клавишу можно назначить только одной кнопке Xbox; клавиши аналогового стика также зарезервированы. Доступны Space, стрелки и поддерживаемые обычные/модификаторные клавиши." Foreground="#94A3B8" TextWrapping="Wrap" Margin="0,7,0,14"/>
                <Grid Margin="0,0,8,7">
                  <Grid.ColumnDefinitions><ColumnDefinition Width="220"/><ColumnDefinition Width="300"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                  <TextBlock Text="КНОПКА XBOX" Foreground="#67D5C2" FontSize="11" FontWeight="Bold"/>
                  <TextBlock Grid.Column="1" Text="КЛАВИША КЛАВИАТУРЫ" Foreground="#67D5C2" FontSize="11" FontWeight="Bold"/>
                  <TextBlock Grid.Column="2" Text="ПРИМЕЧАНИЕ" Foreground="#67D5C2" FontSize="11" FontWeight="Bold"/>
                </Grid>
                <StackPanel x:Name="XboxBindingsPanel"/>
                <TextBlock Text="LT и RT теперь аналоговые: глубина хода назначенной клавиши передаётся в XInput как 0–255. Для полного диапазона установи минимально практическую точку срабатывания клавиши в IO Hub; Deadzone и Full travel берутся из раздела «Аналог». Guide доступна через ViGEm, но отдельные игры могут её игнорировать. Назначенные клавиши перехватываются, пока работает драйвер." Foreground="#94A3B8" TextWrapping="Wrap" Margin="0,12,0,0"/>
                <Button x:Name="ResetXboxBindingsButton" Content="Очистить все кнопки Xbox" HorizontalAlignment="Left" Background="#263751" Margin="0,12,0,0"/>
              </StackPanel>
            </Border>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
              <StackPanel>
                <TextBlock Text="Левый аналоговый стик" FontSize="17" FontWeight="SemiBold"/>
                <TextBlock Text="Эти четыре клавиши задают направление и силу отклонения левого стика. По умолчанию используются WASD. При включённом правом стике его клавиши резервируются отдельно." Foreground="#94A3B8" TextWrapping="Wrap" Margin="0,7,0,14"/>
                <Grid>
                  <Grid.ColumnDefinitions><ColumnDefinition Width="125"/><ColumnDefinition Width="210"/><ColumnDefinition Width="145"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                  <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
                  <TextBlock Text="Вперёд" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="ForwardKeyBox" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="ForwardCaptureButton" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Column="3" Text="Стик вверх" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                  <TextBlock Grid.Row="1" Text="Влево" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="LeftKeyBox" Grid.Row="1" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="LeftCaptureButton" Grid.Row="1" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Row="1" Grid.Column="3" Text="Стик влево" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                  <TextBlock Grid.Row="2" Text="Назад" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="BackwardKeyBox" Grid.Row="2" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="BackwardCaptureButton" Grid.Row="2" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Row="2" Grid.Column="3" Text="Стик вниз" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                  <TextBlock Grid.Row="3" Text="Вправо" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="RightKeyBox" Grid.Row="3" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="RightCaptureButton" Grid.Row="3" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Row="3" Grid.Column="3" Text="Стик вправо" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                </Grid>
                <Button x:Name="ResetLayoutButton" Content="Вернуть WASD" HorizontalAlignment="Left" Background="#263751" Margin="0,10,0,0"/>
              </StackPanel>
            </Border>
            <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
              <StackPanel>
                <TextBlock Text="Правый аналоговый стик" FontSize="17" FontWeight="SemiBold"/>
                <TextBlock Text="Эти четыре клавиши задают направление и силу отклонения правого стика. По умолчанию используются стрелки ← ↓ ↑ →; этот блок настраивает их независимо от левого стика." Foreground="#94A3B8" TextWrapping="Wrap" Margin="0,7,0,14"/>
                <Grid>
                  <Grid.ColumnDefinitions><ColumnDefinition Width="125"/><ColumnDefinition Width="210"/><ColumnDefinition Width="145"/><ColumnDefinition Width="*"/></Grid.ColumnDefinitions>
                  <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
                  <TextBlock Text="Вперёд" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="RightStickForwardKeyBox" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="RightStickForwardCaptureButton" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Column="3" Text="Стик вверх" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                  <TextBlock Grid.Row="1" Text="Влево" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="RightStickLeftKeyBox" Grid.Row="1" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="RightStickLeftCaptureButton" Grid.Row="1" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Row="1" Grid.Column="3" Text="Стик влево" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                  <TextBlock Grid.Row="2" Text="Назад" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="RightStickBackwardKeyBox" Grid.Row="2" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="RightStickBackwardCaptureButton" Grid.Row="2" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Row="2" Grid.Column="3" Text="Стик вниз" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                  <TextBlock Grid.Row="3" Text="Вправо" Foreground="#94A3B8" VerticalAlignment="Center"/><ComboBox x:Name="RightStickRightKeyBox" Grid.Row="3" Grid.Column="1" DisplayMemberPath="Name" SelectedValuePath="Index"/><Button x:Name="RightStickRightCaptureButton" Grid.Row="3" Grid.Column="2" Content="Нажать клавишу…" Padding="8,7"/><TextBlock Grid.Row="3" Grid.Column="3" Text="Стик вправо" Foreground="#94A3B8" VerticalAlignment="Center" Margin="8,0"/>
                </Grid>
                <Button x:Name="ResetRightStickLayoutButton" Content="Вернуть стрелки" HorizontalAlignment="Left" Background="#263751" Margin="0,10,0,0"/>
              </StackPanel>
            </Border>
          </StackPanel>
        </ScrollViewer>
      </TabItem>
      <TabItem Header="Профили">
        <StackPanel Margin="18">
          <TextBlock Text="Профили настроек" FontSize="23" FontWeight="SemiBold" Margin="4,6,4,14"/>
          <Border Background="{StaticResource Panel}" CornerRadius="12" Padding="20" Margin="4">
            <StackPanel>
              <TextBlock Text="Сохранить текущую конфигурацию" FontSize="17" FontWeight="SemiBold"/>
              <StackPanel Orientation="Horizontal" Margin="-4,8,0,0">
                <TextBox x:Name="ProfileNameBox" Width="270" Text="Skyrim"/>
                <Button x:Name="SaveProfileButton" Content="Сохранить профиль" Background="#176A63" BorderBrush="#2AA99A"/>
              </StackPanel>
              <Separator Background="#33465F" Margin="0,18,0,14"/>
              <TextBlock Text="Сохранённые профили" FontSize="17" FontWeight="SemiBold"/>
              <StackPanel Orientation="Horizontal" Margin="-4,8,0,0">
                <ComboBox x:Name="ProfilesBox" Width="270"/>
                <Button x:Name="LoadProfileButton" Content="Загрузить"/>
                <Button x:Name="DeleteProfileButton" Content="Удалить" Background="#59313A" BorderBrush="#8D4B5A"/>
              </StackPanel>
              <TextBlock Text="Профили хранятся в JSON в папке profiles. Они не изменяют прошивку клавиатуры или настройки IO Hub." Foreground="#94A3B8" TextWrapping="Wrap" Margin="4,14,4,0"/>
            </StackPanel>
          </Border>
        </StackPanel>
      </TabItem>
    </TabControl>
  </DockPanel>
</Window>
'@

$reader = New-Object System.Xml.XmlNodeReader $xaml
$Window = [Windows.Markup.XamlReader]::Load($reader)
function Find-Control([string]$Name) { return $Window.FindName($Name) }

# Physical key choices are telemetry indices captured from this Type68 layout.
$KeyChoices = @(
  @{ Name='Esc'; Index=0 }, @{ Name='1'; Index=17 }, @{ Name='2'; Index=18 }, @{ Name='3'; Index=19 }, @{ Name='4'; Index=20 }, @{ Name='5'; Index=21 }, @{ Name='6'; Index=22 }, @{ Name='7'; Index=23 }, @{ Name='8'; Index=24 }, @{ Name='9'; Index=25 }, @{ Name='0'; Index=26 },
  @{ Name='-'; Index=27 }, @{ Name='='; Index=28 }, @{ Name='Backspace'; Index=92 }, @{ Name='Tab'; Index=32 },
  @{ Name='Q'; Index=33 }, @{ Name='W'; Index=34 }, @{ Name='E'; Index=35 }, @{ Name='R'; Index=36 }, @{ Name='T'; Index=37 }, @{ Name='Y'; Index=38 }, @{ Name='U'; Index=39 }, @{ Name='I'; Index=40 }, @{ Name='O'; Index=41 }, @{ Name='P'; Index=42 }, @{ Name='['; Index=43 }, @{ Name=']'; Index=44 }, @{ Name='\'; Index=60 },
  @{ Name='Caps Lock'; Index=48 }, @{ Name='A'; Index=49 }, @{ Name='S'; Index=50 }, @{ Name='D'; Index=51 }, @{ Name='F'; Index=52 }, @{ Name='G'; Index=53 }, @{ Name='H'; Index=54 }, @{ Name='J'; Index=55 }, @{ Name='K'; Index=56 }, @{ Name='L'; Index=57 }, @{ Name=';'; Index=58 }, @{ Name="'"; Index=59 }, @{ Name='Enter'; Index=76 },
  @{ Name='Z'; Index=65 }, @{ Name='X'; Index=66 }, @{ Name='C'; Index=67 }, @{ Name='V'; Index=68 }, @{ Name='B'; Index=69 }, @{ Name='N'; Index=70 }, @{ Name='M'; Index=71 }, @{ Name=','; Index=72 }, @{ Name='.'; Index=73 }, @{ Name='/'; Index=74 },
  @{ Name='←'; Index=88 }, @{ Name='↓'; Index=89 }, @{ Name='↑'; Index=90 }, @{ Name='→'; Index=91 }, @{ Name='Print Screen'; Index=103 }, @{ Name='Page Up'; Index=105 }, @{ Name='Delete'; Index=106 }, @{ Name='Page Down'; Index=108 }
) | ForEach-Object { [pscustomobject]$_ }

$script:XboxControls = @(
  [pscustomobject]@{ Id='a'; Name='A'; Note='Лицевая кнопка' },
  [pscustomobject]@{ Id='b'; Name='B'; Note='Лицевая кнопка' },
  [pscustomobject]@{ Id='x'; Name='X'; Note='Лицевая кнопка' },
  [pscustomobject]@{ Id='y'; Name='Y'; Note='Лицевая кнопка' },
  [pscustomobject]@{ Id='lb'; Name='LB'; Note='Левый бампер' },
  [pscustomobject]@{ Id='rb'; Name='RB'; Note='Правый бампер' },
  [pscustomobject]@{ Id='lt'; Name='LT'; Note='Левый аналоговый триггер · 0–255' },
  [pscustomobject]@{ Id='rt'; Name='RT'; Note='Правый аналоговый триггер · 0–255' },
  [pscustomobject]@{ Id='dpad_up'; Name='D-pad ↑'; Note='Крестовина вверх' },
  [pscustomobject]@{ Id='dpad_down'; Name='D-pad ↓'; Note='Крестовина вниз' },
  [pscustomobject]@{ Id='dpad_left'; Name='D-pad ←'; Note='Крестовина влево' },
  [pscustomobject]@{ Id='dpad_right'; Name='D-pad →'; Note='Крестовина вправо' },
  [pscustomobject]@{ Id='start'; Name='Start'; Note='Кнопка Start' },
  [pscustomobject]@{ Id='back'; Name='Back / View'; Note='Кнопка Back' },
  [pscustomobject]@{ Id='left_thumb'; Name='LS Click'; Note='Нажатие левого стика' },
  [pscustomobject]@{ Id='right_thumb'; Name='RS Click'; Note='Нажатие правого стика' },
  [pscustomobject]@{ Id='guide'; Name='Guide'; Note='Кнопка Xbox / Home' }
)
$ButtonKeyChoices = @([pscustomobject]@{ Name='— Не назначено —'; Index=-1 }, [pscustomobject]@{ Name='Space'; Index=83 }, [pscustomobject]@{ Name='Left Shift'; Index=64 }, [pscustomobject]@{ Name='Right Shift'; Index=75 }, [pscustomobject]@{ Name='Left Ctrl'; Index=80 }, [pscustomobject]@{ Name='Right Ctrl'; Index=87 }, [pscustomobject]@{ Name='Left Win'; Index=81 }, [pscustomobject]@{ Name='Left Alt'; Index=82 }, [pscustomobject]@{ Name='Right Alt'; Index=84 }) + $KeyChoices
$script:ButtonKeyChoices = $ButtonKeyChoices
$script:ButtonCombos = @{}
$script:LastButtonKeys = @{}
$script:AnalogLastKeys = @{}
$script:LoadingConfig = $false
foreach ($control in $script:XboxControls) {
  $row = New-Object Windows.Controls.Grid
  $row.Margin = [Windows.Thickness]::new(0, 1, 0, 1)
  $row.Height = 35
  [void]$row.ColumnDefinitions.Add((New-Object Windows.Controls.ColumnDefinition -Property @{ Width = [Windows.GridLength]::new(220) }))
  [void]$row.ColumnDefinitions.Add((New-Object Windows.Controls.ColumnDefinition -Property @{ Width = [Windows.GridLength]::new(300) }))
  [void]$row.ColumnDefinitions.Add((New-Object Windows.Controls.ColumnDefinition -Property @{ Width = [Windows.GridLength]::new(1, [Windows.GridUnitType]::Star) }))

  $label = New-Object Windows.Controls.TextBlock
  $label.Text = $control.Name
  $label.FontWeight = [Windows.FontWeights]::SemiBold
  $label.VerticalAlignment = [Windows.VerticalAlignment]::Center
  $label.Margin = [Windows.Thickness]::new(0, 0, 8, 0)
  [void]$row.Children.Add($label)

  $combo = New-Object Windows.Controls.ComboBox
  $combo.ItemsSource = $ButtonKeyChoices
  $combo.DisplayMemberPath = 'Name'
  $combo.SelectedValuePath = 'Index'
  $combo.SelectedValue = -1
  $combo.Margin = [Windows.Thickness]::new(4, 2, 4, 2)
  [Windows.Controls.Grid]::SetColumn($combo, 1)
  [void]$row.Children.Add($combo)

  $note = New-Object Windows.Controls.TextBlock
  $note.Text = $control.Note
  $note.Foreground = [Windows.Media.BrushConverter]::new().ConvertFromString('#94A3B8')
  $note.VerticalAlignment = [Windows.VerticalAlignment]::Center
  $note.Margin = [Windows.Thickness]::new(10, 0, 0, 0)
  [Windows.Controls.Grid]::SetColumn($note, 2)
  [void]$row.Children.Add($note)
  [void](Find-Control 'XboxBindingsPanel').Children.Add($row)

  $script:ButtonCombos[$control.Id] = $combo
  $script:LastButtonKeys[$control.Id] = -1
  $comboRef = $combo
  $controlId = $control.Id
  $handler = {
    if ($script:LoadingConfig) { return }
    $selected = -1
    if ($null -ne $comboRef.SelectedValue) { $selected = [int]$comboRef.SelectedValue }
    if ($selected -ge 0) {
      foreach ($otherControl in $script:XboxControls) {
        if ($otherControl.Id -ne $controlId -and [int]$script:ButtonCombos[$otherControl.Id].SelectedValue -eq $selected) {
          $previous = [int]$script:LastButtonKeys[$controlId]
          $script:LoadingConfig = $true
          $comboRef.SelectedValue = $previous
          $script:LoadingConfig = $false
          $selectedName = ($script:ButtonKeyChoices | Where-Object { $_.Index -eq $selected } | Select-Object -First 1).Name
          [System.Windows.MessageBox]::Show("Клавиша '$selectedName' уже назначена кнопке Xbox '$($otherControl.Name)'. Одна клавиша может управлять только одной кнопкой Xbox.", 'Повторная клавиша') | Out-Null
          return
        }
      }
      $analogKeys = @([int](Find-Control 'ForwardKeyBox').SelectedValue, [int](Find-Control 'LeftKeyBox').SelectedValue, [int](Find-Control 'BackwardKeyBox').SelectedValue, [int](Find-Control 'RightKeyBox').SelectedValue)
      if ([bool](Find-Control 'RightStickCheck').IsChecked) {
        $analogKeys += @([int](Find-Control 'RightStickForwardKeyBox').SelectedValue, [int](Find-Control 'RightStickLeftKeyBox').SelectedValue, [int](Find-Control 'RightStickBackwardKeyBox').SelectedValue, [int](Find-Control 'RightStickRightKeyBox').SelectedValue)
      }
      if ($analogKeys -contains $selected) {
        $previous = [int]$script:LastButtonKeys[$controlId]
        $script:LoadingConfig = $true
        $comboRef.SelectedValue = $previous
        $script:LoadingConfig = $false
        [System.Windows.MessageBox]::Show('Эта клавиша уже управляет направлением аналогового стика. Выбери другую клавишу.', 'Клавиша занята стиком') | Out-Null
        return
      }
    }
    $script:LastButtonKeys[$controlId] = $selected
  }.GetNewClosure()
  $combo.Add_SelectionChanged($handler)
}

$leftAnalogControlNames = @('ForwardKeyBox','LeftKeyBox','BackwardKeyBox','RightKeyBox')
$rightAnalogControlNames = @('RightStickForwardKeyBox','RightStickLeftKeyBox','RightStickBackwardKeyBox','RightStickRightKeyBox')
$analogControlNames = @($leftAnalogControlNames) + @($rightAnalogControlNames)
foreach ($controlName in $analogControlNames) {
  $combo = Find-Control $controlName
  foreach ($choice in $KeyChoices) { [void]$combo.Items.Add($choice) }
  $script:AnalogLastKeys[$controlName] = -1
  $comboRef = $combo
  $comboName = $controlName
  $handler = {
    if ($script:LoadingConfig) { return }
    $selected = -1
    if ($null -ne $comboRef.SelectedValue) { $selected = [int]$comboRef.SelectedValue }
    if ($selected -ge 0) {
      $otherNames = if ($leftAnalogControlNames -contains $comboName) { @($leftAnalogControlNames) } else { @($rightAnalogControlNames) }
      if ([bool](Find-Control 'RightStickCheck').IsChecked) { $otherNames = @($analogControlNames) }
      foreach ($otherName in $otherNames) {
        if ($otherName -ne $comboName -and [int](Find-Control $otherName).SelectedValue -eq $selected) {
          $previous = [int]$script:AnalogLastKeys[$comboName]
          $script:LoadingConfig = $true
          $comboRef.SelectedValue = $previous
          $script:LoadingConfig = $false
          [System.Windows.MessageBox]::Show('Эта клавиша уже назначена другому направлению стика.', 'Клавиша занята') | Out-Null
          return
        }
      }
      foreach ($control in $script:XboxControls) {
        if ([int]$script:ButtonCombos[$control.Id].SelectedValue -eq $selected) {
          $previous = [int]$script:AnalogLastKeys[$comboName]
          $script:LoadingConfig = $true
          $comboRef.SelectedValue = $previous
          $script:LoadingConfig = $false
          [System.Windows.MessageBox]::Show('Эта клавиша уже назначена кнопке Xbox. Выбери другую.', 'Клавиша занята') | Out-Null
          return
        }
      }
    }
    $script:AnalogLastKeys[$comboName] = $selected
  }.GetNewClosure()
  $combo.Add_SelectionChanged($handler)
}

# WPF Key enum names -> Type68 firmware telemetry indices. Capture is based on
# physical key positions exposed by Windows; unsupported/modifier keys are rejected.
$KeyEventToIndex = @{
  Escape=0; D1=17; D2=18; D3=19; D4=20; D5=21; D6=22; D7=23; D8=24; D9=25; D0=26
  OemMinus=27; OemPlus=28; Back=92; Tab=32
  Q=33; W=34; E=35; R=36; T=37; Y=38; U=39; I=40; O=41; P=42
  OemOpenBrackets=43; Oem4=43; OemCloseBrackets=44; Oem6=44; Oem5=60
  CapsLock=48; Capital=48; A=49; S=50; D=51; F=52; G=53; H=54; J=55; K=56; L=57
  Oem1=58; OemQuotes=59; Oem7=59; Return=76; Enter=76
  Z=65; X=66; C=67; V=68; B=69; N=70; M=71
  OemComma=72; OemPeriod=73; OemQuestion=74
  Left=88; Down=89; Up=90; Right=91; Snapshot=103; PageUp=105; Prior=105; Delete=106; PageDown=108; Next=108
}
$script:CaptureTarget = $null
$script:CaptureButton = $null
$script:CaptureButtonCaption = 'Нажать клавишу…'
$script:DriverProcess = $null
$script:StdoutFile = $null
$script:StderrFile = $null
$script:LastLogText = ''
$script:BuildFileStamp = $null
$script:DriverBuildCompatible = $false

function Update-DriverBuildStatus {
  $hasSourceBuild = (Test-Path (Join-Path $Root 'Cargo.toml')) -and (Test-Path $BuildScript)
  $buildButton = Find-Control 'BuildButton'
  if (-not $hasSourceBuild) {
    $buildButton.Visibility = [System.Windows.Visibility]::Collapsed
  } else {
    $buildButton.Visibility = [System.Windows.Visibility]::Visible
  }
  if (-not (Test-Path $Driver)) {
    $script:BuildFileStamp = $null
    $script:DriverBuildCompatible = $false
  } else {
    $stamp = (Get-Item $Driver).LastWriteTimeUtc.Ticks
    if ($stamp -ne $script:BuildFileStamp) {
      $script:BuildFileStamp = $stamp
      try {
        $helpText = (& $Driver help 2>&1 | Out-String)
        $script:DriverBuildCompatible = ($helpText.Contains('--control-port PORT') -and $helpText.Contains('--button-map MAP') -and $helpText.Contains('--analog-map KEYS') -and $helpText.Contains('--right-stick') -and $helpText.Contains('--right-analog-map KEYS'))
      } catch { $script:DriverBuildCompatible = $false }
    }
  }
  if ($script:DriverBuildCompatible) {
    (Find-Control 'BuildText').Text = 'Драйвер готов к запуску.'
  } elseif (Test-Path $Driver) {
    (Find-Control 'BuildText').Text = if ($hasSourceBuild) { 'Сборка устарела. Нажми «Собрать из исходников».' } else { 'Исполняемый файл несовместим. Скачай актуальный пакет Type68 Control Center.' }
  } else {
    (Find-Control 'BuildText').Text = if ($hasSourceBuild) { 'Исполняемый файл драйвера ещё не собран.' } else { 'Файл драйвера отсутствует. Переустанови пакет Type68 Control Center.' }
  }
}

function Set-Status([string]$Text, [string]$Color) {
  (Find-Control 'StatusText').Text = $Text
  (Find-Control 'StatusDot').Fill = [Windows.Media.BrushConverter]::new().ConvertFromString($Color)
}
function Get-SelectedTag($Combo) {
  if ($null -eq $Combo.SelectedItem) { return '' }
  return [string]$Combo.SelectedItem.Tag
}
function Get-Config {
  $full = 0.0; $dead = 0.0
  $fullText = ([string](Find-Control 'FullMmBox').Text).Replace(',', '.')
  $deadText = ([string](Find-Control 'DeadzoneBox').Text).Replace(',', '.')
  if (-not [double]::TryParse($fullText, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$full)) { throw 'Укажи числовое значение полного хода.' }
  if (-not [double]::TryParse($deadText, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$dead)) { throw 'Укажи числовое значение мёртвой зоны.' }
  if ($full -le 0 -or $full -gt 6) { throw 'Полный ход должен быть больше 0 и не более 6 мм.' }
  if ($dead -lt 0 -or $dead -ge $full) { throw 'Мёртвая зона должна быть неотрицательной и меньше полного хода.' }

  $forward = [int](Find-Control 'ForwardKeyBox').SelectedValue
  $left = [int](Find-Control 'LeftKeyBox').SelectedValue
  $backward = [int](Find-Control 'BackwardKeyBox').SelectedValue
  $right = [int](Find-Control 'RightKeyBox').SelectedValue
  $analogKeys = @($forward, $left, $backward, $right)
  if (@($analogKeys | Sort-Object -Unique).Count -ne 4) { throw 'Для четырёх направлений левого стика нужно выбрать четыре разные физические клавиши.' }

  $rightForward = [int](Find-Control 'RightStickForwardKeyBox').SelectedValue
  $rightLeft = [int](Find-Control 'RightStickLeftKeyBox').SelectedValue
  $rightBackward = [int](Find-Control 'RightStickBackwardKeyBox').SelectedValue
  $rightRight = [int](Find-Control 'RightStickRightKeyBox').SelectedValue
  $rightStickKeys = @($rightForward, $rightLeft, $rightBackward, $rightRight)
  if (@($rightStickKeys | Sort-Object -Unique).Count -ne 4) { throw 'Для четырёх направлений правого стика нужно выбрать четыре разные физические клавиши.' }

  $rightStickEnabled = [bool](Find-Control 'RightStickCheck').IsChecked
  $reservedAnalogKeys = @($analogKeys)
  if ($rightStickEnabled) {
    $reservedAnalogKeys += $rightStickKeys
    if (@($reservedAnalogKeys | Sort-Object -Unique).Count -ne 8) {
      throw 'Левый и правый стики не могут использовать одну физическую клавишу одновременно.'
    }
  }

  $buttonMap = [ordered]@{}
  $assignedKeys = @()
  foreach ($control in $script:XboxControls) {
    $selected = -1
    if ($null -ne $script:ButtonCombos[$control.Id].SelectedValue) { $selected = [int]$script:ButtonCombos[$control.Id].SelectedValue }
    $buttonMap[$control.Id] = $selected
    if ($selected -ge 0) {
      if ($assignedKeys -contains $selected) {
        $choiceName = ($ButtonKeyChoices | Where-Object { $_.Index -eq $selected } | Select-Object -First 1).Name
        throw "Клавиша '$choiceName' назначена нескольким кнопкам Xbox. Для каждой кнопки нужна отдельная клавиша."
      }
      if ($reservedAnalogKeys -contains $selected) {
        $choiceName = ($ButtonKeyChoices | Where-Object { $_.Index -eq $selected } | Select-Object -First 1).Name
        throw "Клавиша '$choiceName' уже управляет аналоговым стиком. Не назначай её второй раз кнопке Xbox."
      }
      $assignedKeys += $selected
    }
  }

  return [pscustomobject]@{
    FullMm = $full.ToString('0.00', [Globalization.CultureInfo]::InvariantCulture)
    DeadzoneMm = $dead.ToString('0.00', [Globalization.CultureInfo]::InvariantCulture)
    Socd = (Get-SelectedTag (Find-Control 'SocdBox'))
    Curve = (Get-SelectedTag (Find-Control 'CurveBox'))
    BlockAnalogKeys = [bool](Find-Control 'BlockKeysCheck').IsChecked
    TraceAxes = [bool](Find-Control 'TraceCheck').IsChecked
    ButtonMap = [pscustomobject]$buttonMap
    ForwardKey = $forward
    LeftKey = $left
    BackwardKey = $backward
    RightKey = $right
    RightStickForwardKey = $rightForward
    RightStickLeftKey = $rightLeft
    RightStickBackwardKey = $rightBackward
    RightStickRightKey = $rightRight
    RightStickEnabled = $rightStickEnabled
  }
}
function Apply-Config($Config) {
  $script:LoadingConfig = $true
  try {
    (Find-Control 'FullMmBox').Text = [string]$Config.FullMm
    (Find-Control 'DeadzoneBox').Text = [string]$Config.DeadzoneMm
    $socd = [string]$Config.Socd
    foreach ($item in (Find-Control 'SocdBox').Items) { if ($item.Tag -eq $socd) { (Find-Control 'SocdBox').SelectedItem = $item } }
    $curve = 'linear'
    if ($null -ne $Config.PSObject.Properties['Curve'] -and -not [string]::IsNullOrWhiteSpace([string]$Config.Curve)) { $curve = [string]$Config.Curve }
    foreach ($item in (Find-Control 'CurveBox').Items) { if ($item.Tag -eq $curve) { (Find-Control 'CurveBox').SelectedItem = $item } }
    (Find-Control 'BlockKeysCheck').IsChecked = [bool]$Config.BlockAnalogKeys
    (Find-Control 'TraceCheck').IsChecked = [bool]$Config.TraceAxes
    $rightStickEnabled = $false
    if ($null -ne $Config.PSObject.Properties['RightStickEnabled']) { $rightStickEnabled = [bool]$Config.RightStickEnabled }
    (Find-Control 'RightStickCheck').IsChecked = $rightStickEnabled

    $keyDefaults = @{
      ForwardKey = 34; LeftKey = 49; BackwardKey = 50; RightKey = 51
      RightStickForwardKey = 90; RightStickLeftKey = 88; RightStickBackwardKey = 89; RightStickRightKey = 91
    }
    foreach ($entry in @(
      @{Name='ForwardKeyBox'; Config='ForwardKey'}, @{Name='LeftKeyBox'; Config='LeftKey'},
      @{Name='BackwardKeyBox'; Config='BackwardKey'}, @{Name='RightKeyBox'; Config='RightKey'},
      @{Name='RightStickForwardKeyBox'; Config='RightStickForwardKey'}, @{Name='RightStickLeftKeyBox'; Config='RightStickLeftKey'},
      @{Name='RightStickBackwardKeyBox'; Config='RightStickBackwardKey'}, @{Name='RightStickRightKeyBox'; Config='RightStickRightKey'}
    )) {
      $selectedIndex = $keyDefaults[$entry.Config]
      if ($null -ne $Config.PSObject.Properties[$entry.Config]) { $selectedIndex = [int]$Config.($entry.Config) }
      (Find-Control $entry.Name).SelectedValue = $selectedIndex
      $script:AnalogLastKeys[$entry.Name] = $selectedIndex
    }

    foreach ($control in $script:XboxControls) {
      $selectedIndex = -1
      if ($null -ne $Config.PSObject.Properties['ButtonMap'] -and $null -ne $Config.ButtonMap -and $null -ne $Config.ButtonMap.PSObject.Properties[$control.Id]) {
        $selectedIndex = [int]$Config.ButtonMap.($control.Id)
      } elseif ($null -ne $Config.PSObject.Properties['SpaceButton']) {
        # Import profiles from Control Center v0.1-v0.3: SpaceButton=Y becomes Y <- Space.
        $legacy = [string]$Config.SpaceButton
        if ($legacy -ne 'off' -and $legacy -eq $control.Id) { $selectedIndex = 83 }
      }
      $script:ButtonCombos[$control.Id].SelectedValue = $selectedIndex
      $script:LastButtonKeys[$control.Id] = $selectedIndex
    }
  } finally {
    $script:LoadingConfig = $false
  }
}

function Stop-KeyCapture {
  if ($null -ne $script:CaptureButton) { $script:CaptureButton.Content = $script:CaptureButtonCaption }
  $script:CaptureTarget = $null
  $script:CaptureButton = $null
}
function Start-KeyCapture([string]$ComboName, [string]$ButtonName, [string]$DirectionLabel) {
  if ($null -ne $script:DriverProcess -and -not $script:DriverProcess.HasExited) {
    [System.Windows.MessageBox]::Show('Сначала останови виртуальный контроллер, затем меняй раскладку.', 'Type68') | Out-Null
    return
  }
  Stop-KeyCapture
  $script:CaptureTarget = $ComboName
  $script:CaptureButton = Find-Control $ButtonName
  $script:CaptureButtonCaption = 'Нажать клавишу…'
  $script:CaptureButton.Content = 'Нажми клавишу…'
  (Find-Control 'FooterText').Text = "Ожидаю физическую клавишу для направления '$DirectionLabel'. Esc отменяет назначение."
  $Window.Activate() | Out-Null
  $script:CaptureButton.Focus() | Out-Null
}
$Window.Add_PreviewKeyDown({
  param($sender, $e)
  if ($null -eq $script:CaptureTarget) { return }
  $pressedKey = $e.Key
  if ($pressedKey -eq [System.Windows.Input.Key]::System) { $pressedKey = $e.SystemKey }
  if ($pressedKey -eq [System.Windows.Input.Key]::Escape) {
    Stop-KeyCapture
    (Find-Control 'FooterText').Text = 'Назначение отменено.'
    $e.Handled = $true
    return
  }
  $keyName = $pressedKey.ToString()
  if (-not $KeyEventToIndex.ContainsKey($keyName)) {
    (Find-Control 'FooterText').Text = "Клавиша '$keyName' не поддерживается для аналогового направления. Выбери обычную клавишу из карты Type68."
    $e.Handled = $true
    return
  }
  $index = [int]$KeyEventToIndex[$keyName]
  $otherBoxes = if ($leftAnalogControlNames -contains $script:CaptureTarget) { @($leftAnalogControlNames) } else { @($rightAnalogControlNames) }
  if ([bool](Find-Control 'RightStickCheck').IsChecked) { $otherBoxes = @($analogControlNames) }
  $otherBoxes = $otherBoxes | Where-Object { $_ -ne $script:CaptureTarget }
  foreach ($otherName in $otherBoxes) {
    if ([int](Find-Control $otherName).SelectedValue -eq $index) {
      (Find-Control 'FooterText').Text = "Клавиша '$keyName' уже назначена другому направлению. Выбери другую."
      $e.Handled = $true
      return
    }
  }
  $target = Find-Control $script:CaptureTarget
  $target.SelectedValue = $index
  if ([int]$target.SelectedValue -ne $index) {
    Stop-KeyCapture
    (Find-Control 'FooterText').Text = 'Назначение отклонено: клавиша уже используется другой привязкой.'
    $e.Handled = $true
    return
  }
  $assignedName = $keyName
  foreach ($choice in $target.Items) { if ([int]$choice.Index -eq $index) { $assignedName = [string]$choice.Name; break } }
  Stop-KeyCapture
  (Find-Control 'FooterText').Text = "Для направления назначена клавиша '$assignedName'. Сохрани профиль, чтобы не потерять раскладку."
  $e.Handled = $true
})

function Refresh-Profiles {
  $combo = Find-Control 'ProfilesBox'
  $combo.Items.Clear()
  Get-ChildItem -Path $ProfilesDir -Filter '*.json' -File -ErrorAction SilentlyContinue | Sort-Object Name | ForEach-Object { [void]$combo.Items.Add([System.IO.Path]::GetFileNameWithoutExtension($_.Name)) }
  if ($combo.Items.Count -gt 0) { $combo.SelectedIndex = 0 }
}
function Add-LogLine([string]$Line) {
  $box = Find-Control 'LogBox'
  if ([string]::IsNullOrWhiteSpace($Line)) { return }
  $box.AppendText($Line + [Environment]::NewLine)
  if ($box.LineCount -gt 1000) { $box.Text = ($box.Text -split "`r?`n" | Select-Object -Last 700) -join [Environment]::NewLine }
  $box.ScrollToEnd()
}
function Refresh-Log {
  if ($null -eq $script:StdoutFile) { return }
  $lines = @()
  if (Test-Path $script:StdoutFile) { $lines += Get-Content -Path $script:StdoutFile -Tail 30 -ErrorAction SilentlyContinue }
  if (Test-Path $script:StderrFile) { $lines += Get-Content -Path $script:StderrFile -Tail 15 -ErrorAction SilentlyContinue }
  $joined = ($lines -join [Environment]::NewLine)
  if ($joined -ne $script:LastLogText) {
    $script:LastLogText = $joined
    $box = Find-Control 'LogBox'
    $box.Text = $joined
    $box.ScrollToEnd()
  }
}
function Check-Device {
  Update-DriverBuildStatus
  if (-not $script:DriverBuildCompatible) { (Find-Control 'DeviceText').Text = 'Сначала собери актуальную версию драйвера кнопкой «Собрать драйвер».'; return }
  if ($null -ne $script:DriverProcess -and -not $script:DriverProcess.HasExited) { (Find-Control 'DeviceText').Text = 'Драйвер уже работает. Останови его перед проверкой HID-интерфейса.'; return }
  try {
    $result = (& $Driver list 2>&1 | Out-String)
    # hid.rs prints: "-> matching IO Type 68 Magnetic vendor interface".
    # Also accept the exact HID identity line, so harmless wording changes
    # in the CLI output cannot make a connected keyboard appear missing.
    $hasVendorInterface = ($result -match '(?im)^\s*->\s*matching IO Type 68(?: Magnetic)? vendor interface\s*$') -or
                          ($result -match '(?im)VID:PID=0c45:0256.*usage_page=ff68.*usage=0061')
    if ($hasVendorInterface) {
      (Find-Control 'DeviceText').Text = 'Найдена IO Type 68 Magnetic BL: vendor HID (VID:PID 0C45:0256, usage page FF68 / usage 0061).'
      Set-Status 'Клавиатура обнаружена' '#67D5C2'
    } else {
      (Find-Control 'DeviceText').Text = 'Интерфейс клавиатуры не найден. Закрой IO Hub и переподключи клавиатуру.'
      Set-Status 'Клавиатура не обнаружена' '#F59E0B'
    }
  } catch {
    (Find-Control 'DeviceText').Text = "Device check failed: $($_.Exception.Message)"
    Set-Status 'Ошибка проверки' '#F87171'
  }
}
function Start-Driver {
  if ($null -ne $script:DriverProcess -and -not $script:DriverProcess.HasExited) { return }
  Update-DriverBuildStatus
  if (-not $script:DriverBuildCompatible) { [System.Windows.MessageBox]::Show('Исполняемый файл драйвера отсутствует или несовместим. Установи актуальный пакет Type68 Control Center.', 'Type68') | Out-Null; return }
  try { $cfg = Get-Config } catch { [System.Windows.MessageBox]::Show($_.Exception.Message, 'Некорректные настройки') | Out-Null; return }
  $analogMap = "$($cfg.ForwardKey),$($cfg.LeftKey),$($cfg.BackwardKey),$($cfg.RightKey)"
  $rightAnalogMap = "$($cfg.RightStickForwardKey),$($cfg.RightStickLeftKey),$($cfg.RightStickBackwardKey),$($cfg.RightStickRightKey)"
  $buttonPairs = @()
  foreach ($control in $script:XboxControls) {
    $keyIndex = [int]$cfg.ButtonMap.($control.Id)
    if ($keyIndex -ge 0) { $buttonPairs += "$keyIndex=$($control.Id)" }
  }
  $buttonMapArg = if ($buttonPairs.Count -gt 0) { $buttonPairs -join ',' } else { 'none' }
  $driverArgs = @('gamepad', '--full-mm', $cfg.FullMm, '--deadzone-mm', $cfg.DeadzoneMm, '--socd', $cfg.Socd, '--curve', $cfg.Curve, '--analog-map', $analogMap, '--right-analog-map', $rightAnalogMap, '--button-map', $buttonMapArg, '--control-port', [string]$ControlPort)
  if (-not $cfg.BlockAnalogKeys) { $driverArgs += '--no-block-keys' }
  if ($cfg.RightStickEnabled) { $driverArgs += '--right-stick' }
  if ($cfg.TraceAxes) { $driverArgs += '--trace-axes' }
  $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
  $script:StdoutFile = Join-Path $LogsDir "driver-$stamp.out.log"
  $script:StderrFile = Join-Path $LogsDir "driver-$stamp.err.log"
  $script:LastLogText = ''
  (Find-Control 'LogBox').Clear()
  try {
    $script:DriverProcess = Start-Process -FilePath $Driver -ArgumentList $driverArgs -WorkingDirectory $Root -WindowStyle Hidden -PassThru -RedirectStandardOutput $script:StdoutFile -RedirectStandardError $script:StderrFile
    (Find-Control 'StartButton').IsEnabled = $false
    (Find-Control 'StopButton').IsEnabled = $true
    Set-Status 'Запуск контроллера…' '#F59E0B'
    (Find-Control 'DeviceText').Text = 'Процесс запущен. Ожидаю подтверждения подключения к клавиатуре и создания виртуального контроллера…'
    (Find-Control 'FooterText').Text = "Запуск драйвера (PID $($script:DriverProcess.Id)); проверка готовности…"
  } catch {
    Set-Status 'Ошибка запуска' '#F87171'
    [System.Windows.MessageBox]::Show($_.Exception.Message, 'Не удалось запустить драйвер') | Out-Null
  }
}
function Stop-Driver {
  if ($null -eq $script:DriverProcess -or $script:DriverProcess.HasExited) { return }
  try {
    $client = $null
    $connected = $false
    for ($attempt = 0; $attempt -lt 30 -and -not $connected; $attempt++) {
      try { $client = New-Object System.Net.Sockets.TcpClient; $client.Connect('127.0.0.1', $ControlPort); $connected = $true }
      catch { if ($null -ne $client) { $client.Close() }; Start-Sleep -Milliseconds 200 }
    }
    if (-not $connected) { throw 'The driver control listener is not available yet.' }
    $stream = $client.GetStream()
    $bytes = [Text.Encoding]::ASCII.GetBytes("STOP`n")
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Flush()
    $client.Close()
    if (-not $script:DriverProcess.WaitForExit(3500)) {
      [System.Windows.MessageBox]::Show('The driver did not respond to the clean stop request. It is still running; close this dialog and retry after checking the log.', 'Остановка не завершена') | Out-Null
      return
    }
    Refresh-Log
    Set-Status 'Драйвер остановлен' '#94A3B8'
    (Find-Control 'StartButton').IsEnabled = $true
    (Find-Control 'StopButton').IsEnabled = $false
    (Find-Control 'FooterText').Text = 'Остановлено корректно · оси центрированы · телеметрия выключена.'
  } catch {
    [System.Windows.MessageBox]::Show("Could not send clean stop: $($_.Exception.Message)`nCheck whether the driver has finished initializing.", 'Ошибка остановки') | Out-Null
  }
}

# Default configuration: neutral Xbox button map, matching profiles/Default.json. Game-specific bindings live in named profiles.
$defaultButtonMap = [pscustomobject]@{ a=-1; b=-1; x=-1; y=-1; lb=-1; rb=-1; lt=-1; rt=-1; dpad_up=-1; dpad_down=-1; dpad_left=-1; dpad_right=-1; start=-1; back=-1; left_thumb=-1; right_thumb=-1; guide=-1 }
$defaultConfig = [pscustomobject]@{ FullMm = '3.58'; DeadzoneMm = '0.15'; Socd = 'subtract'; BlockAnalogKeys = $true; TraceAxes = $false; Curve = 'linear'; RightStickEnabled = $true; ButtonMap = $defaultButtonMap; ForwardKey = 34; LeftKey = 49; BackwardKey = 50; RightKey = 51; RightStickForwardKey = 90; RightStickLeftKey = 88; RightStickBackwardKey = 89; RightStickRightKey = 91 }
Apply-Config $defaultConfig
Refresh-Profiles
Update-DriverBuildStatus

(Find-Control 'RefreshButton').Add_Click({ Check-Device })
(Find-Control 'StartButton').Add_Click({ Start-Driver })
(Find-Control 'StopButton').Add_Click({ Stop-Driver })
(Find-Control 'BuildButton').Add_Click({
  if (-not (Test-Path $BuildScript)) { [System.Windows.MessageBox]::Show('build-windows.ps1 was not found.', 'Type68') | Out-Null; return }
  Start-Process -FilePath 'powershell.exe' -WorkingDirectory $Root -ArgumentList @('-NoExit','-NoProfile','-ExecutionPolicy','Bypass','-File',('"' + $BuildScript + '"'))
})
(Find-Control 'OpenLogButton').Add_Click({ Start-Process explorer.exe $LogsDir })
foreach ($capture in @(
  @{ Combo='ForwardKeyBox'; Button='ForwardCaptureButton'; Label='Вперёд' },
  @{ Combo='LeftKeyBox'; Button='LeftCaptureButton'; Label='Влево' },
  @{ Combo='BackwardKeyBox'; Button='BackwardCaptureButton'; Label='Назад' },
  @{ Combo='RightKeyBox'; Button='RightCaptureButton'; Label='Вправо' },
  @{ Combo='RightStickForwardKeyBox'; Button='RightStickForwardCaptureButton'; Label='правого стика — вперёд' },
  @{ Combo='RightStickLeftKeyBox'; Button='RightStickLeftCaptureButton'; Label='правого стика — влево' },
  @{ Combo='RightStickBackwardKeyBox'; Button='RightStickBackwardCaptureButton'; Label='правого стика — назад' },
  @{ Combo='RightStickRightKeyBox'; Button='RightStickRightCaptureButton'; Label='правого стика — вправо' }
)) {
  $button = Find-Control $capture.Button
  $comboName = $capture.Combo
  $buttonName = $capture.Button
  $label = $capture.Label
  $button.Add_Click({ Start-KeyCapture $comboName $buttonName $label }.GetNewClosure())
}
(Find-Control 'ResetLayoutButton').Add_Click({
  Stop-KeyCapture
  $script:LoadingConfig = $true
  (Find-Control 'ForwardKeyBox').SelectedValue = 34; $script:AnalogLastKeys['ForwardKeyBox'] = 34
  (Find-Control 'LeftKeyBox').SelectedValue = 49; $script:AnalogLastKeys['LeftKeyBox'] = 49
  (Find-Control 'BackwardKeyBox').SelectedValue = 50; $script:AnalogLastKeys['BackwardKeyBox'] = 50
  (Find-Control 'RightKeyBox').SelectedValue = 51; $script:AnalogLastKeys['RightKeyBox'] = 51
  $script:LoadingConfig = $false
  (Find-Control 'FooterText').Text = 'Раскладка возвращена к WASD.'
})
(Find-Control 'ResetRightStickLayoutButton').Add_Click({
  Stop-KeyCapture
  $script:LoadingConfig = $true
  (Find-Control 'RightStickForwardKeyBox').SelectedValue = 90; $script:AnalogLastKeys['RightStickForwardKeyBox'] = 90
  (Find-Control 'RightStickLeftKeyBox').SelectedValue = 88; $script:AnalogLastKeys['RightStickLeftKeyBox'] = 88
  (Find-Control 'RightStickBackwardKeyBox').SelectedValue = 89; $script:AnalogLastKeys['RightStickBackwardKeyBox'] = 89
  (Find-Control 'RightStickRightKeyBox').SelectedValue = 91; $script:AnalogLastKeys['RightStickRightKeyBox'] = 91
  $script:LoadingConfig = $false
  (Find-Control 'FooterText').Text = 'Раскладка правого стика возвращена к стрелкам.'
})
(Find-Control 'ResetXboxBindingsButton').Add_Click({
  if ($null -ne $script:DriverProcess -and -not $script:DriverProcess.HasExited) { [System.Windows.MessageBox]::Show('Сначала останови контроллер, затем меняй привязки.', 'Type68') | Out-Null; return }
  $script:LoadingConfig = $true
  foreach ($control in $script:XboxControls) { $script:ButtonCombos[$control.Id].SelectedValue = -1; $script:LastButtonKeys[$control.Id] = -1 }
  $script:LoadingConfig = $false
  (Find-Control 'FooterText').Text = 'Все кнопки Xbox очищены.'
})
(Find-Control 'SaveProfileButton').Add_Click({
  Stop-KeyCapture
  $name = (Find-Control 'ProfileNameBox').Text.Trim()
  if ([string]::IsNullOrWhiteSpace($name) -or $name -match '[\\/:*?"<>|]') { [System.Windows.MessageBox]::Show('Use a profile name without \\ / : * ? " < > |', 'Некорректное имя') | Out-Null; return }
  try { $cfg = Get-Config; $cfg | ConvertTo-Json -Depth 4 | Set-Content -Path (Join-Path $ProfilesDir ($name + '.json')) -Encoding UTF8; Refresh-Profiles; (Find-Control 'FooterText').Text = "Профиль '$name' сохранён." } catch { [System.Windows.MessageBox]::Show($_.Exception.Message, 'Не удалось сохранить') | Out-Null }
})
(Find-Control 'LoadProfileButton').Add_Click({
  Stop-KeyCapture
  $name = [string](Find-Control 'ProfilesBox').SelectedItem
  if ([string]::IsNullOrWhiteSpace($name)) { return }
  try { $cfg = Get-Content -Raw -Path (Join-Path $ProfilesDir ($name + '.json')) | ConvertFrom-Json; Apply-Config $cfg; (Find-Control 'FooterText').Text = "Профиль '$name' загружен." } catch { [System.Windows.MessageBox]::Show($_.Exception.Message, 'Не удалось загрузить') | Out-Null }
})
(Find-Control 'DeleteProfileButton').Add_Click({
  $name = [string](Find-Control 'ProfilesBox').SelectedItem
  if ([string]::IsNullOrWhiteSpace($name)) { return }
  $answer = [System.Windows.MessageBox]::Show("Delete profile '$name'?", 'Подтверждение удаления', [System.Windows.MessageBoxButton]::YesNo, [System.Windows.MessageBoxImage]::Warning)
  if ($answer -eq [System.Windows.MessageBoxResult]::Yes) { Remove-Item -Path (Join-Path $ProfilesDir ($name + '.json')) -ErrorAction SilentlyContinue; Refresh-Profiles }
})

$timer = New-Object System.Windows.Threading.DispatcherTimer
$timer.Interval = [TimeSpan]::FromMilliseconds(700)
$timer.Add_Tick({
  Refresh-Log
  Update-DriverBuildStatus
  if ($null -ne $script:DriverProcess -and $script:DriverProcess.HasExited) {
    (Find-Control 'StartButton').IsEnabled = $true
    (Find-Control 'StopButton').IsEnabled = $false
    Set-Status 'Драйвер остановлен' '#94A3B8'
    (Find-Control 'FooterText').Text = "Драйвер завершился с кодом $($script:DriverProcess.ExitCode)."
    (Find-Control 'DeviceText').Text = 'Драйвер завершился. Проверь журнал на вкладке «Журнал».'
    $script:DriverProcess = $null
  } elseif ($null -ne $script:DriverProcess) {
    if ($script:LastLogText -match '(?im)^Listening for Hall telemetry\.') {
      Set-Status 'Контроллер работает' '#67D5C2'
      (Find-Control 'DeviceText').Text = 'Клавиатура открыта, виртуальный Xbox 360 Controller создан. Можно проверять ввод в joy.cpl.'
      (Find-Control 'FooterText').Text = "Контроллер готов (PID $($script:DriverProcess.Id))."
    } else {
      Set-Status 'Запуск контроллера…' '#F59E0B'
    }
  }
})
$timer.Start()
$Window.Add_Closing({
  param($sender, $e)
  if ($null -ne $script:DriverProcess -and -not $script:DriverProcess.HasExited) {
    $answer = [System.Windows.MessageBox]::Show('Виртуальный контроллер ещё работает. Корректно остановить его и закрыть панель управления?', 'Драйвер работает', [System.Windows.MessageBoxButton]::YesNo, [System.Windows.MessageBoxImage]::Question)
    if ($answer -eq [System.Windows.MessageBoxResult]::Yes) { Stop-Driver; if ($null -ne $script:DriverProcess -and -not $script:DriverProcess.HasExited) { $e.Cancel = $true } }
    else { $e.Cancel = $true }
  }
})

if ($env:TYPE68_SMOKE_TEST -eq '1') {
  Write-Output 'TYPE68_SMOKE_TEST_OK'
  return
}

[void]$Window.ShowDialog()
