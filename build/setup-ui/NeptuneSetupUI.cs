using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Forms;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Shapes;
using System.Windows.Threading;

using Application = System.Windows.Application;
using Button = System.Windows.Controls.Button;
using CheckBox = System.Windows.Controls.CheckBox;
using Color = System.Windows.Media.Color;
using Cursors = System.Windows.Input.Cursors;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using KeyEventArgs = System.Windows.Input.KeyEventArgs;
using MessageBox = System.Windows.MessageBox;
using MouseButtonEventArgs = System.Windows.Input.MouseButtonEventArgs;
using Orientation = System.Windows.Controls.Orientation;
using Panel = System.Windows.Controls.Panel;
using Path = System.IO.Path;
using ScrollViewer = System.Windows.Controls.ScrollViewer;
using TextBox = System.Windows.Controls.TextBox;
using UserControl = System.Windows.Controls.UserControl;
using VerticalAlignment = System.Windows.VerticalAlignment;

namespace NeptuneSetup
{
    public class Program
    {
        [STAThread]
        public static int Main(string[] args)
        {
            try
            {
                var app = new Application();
                var window = new SetupMainWindow(args);
                app.Run(window);
                return window.ExitCode;
            }
            catch (Exception ex)
            {
                try
                {
                    File.AppendAllText(
                        Path.Combine(Path.GetTempPath(), "neptune_setup_fatal.log"),
                        DateTime.Now.ToString("s") + " [FATAL] " + ex.ToString() + Environment.NewLine,
                        Encoding.UTF8
                    );
                }
                catch { }
                return 1;
            }
        }
    }

    public class SetupMainWindow : Window
    {
        public int ExitCode { get; private set; }

        private readonly string[] _args;
        private readonly bool _isUninstallMode;
        private readonly string _pluginsDir;
        private readonly string _cmdFile;
        private readonly string _stageFile;
        private readonly string _metaFile;

        // Web Yukleyici ve Bulut Guncelleme Durumu
        private readonly bool _isWebMode;
        private bool _isUpdateMode;
        private bool _isAlreadyInstalled;
        private bool _isUninstallActive = false;
        private string _localInstalledVersion = "";
        private string _remoteVersion = "26.2.0";
        private string _remoteExeName = "NeptuneMusicV26.2.exe";
        private bool _manifestLoaded = false;
        private string _remotePayloadUrl = "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/NeptuneMusicV26.2.exe";
        private long _remotePayloadSize = 185L * 1024L * 1024L;
        private string _remoteReleaseNotes = "";
        private System.Net.WebClient _downloadClient;
        private Stopwatch _downloadStopwatch;
        private long _downloadPrevBytes = 0;
        private double _downloadCurrentSpeedMBps = 0.0;
        private string _downloadedPayloadPath = "";
        private int _downloadAttemptIndex = 0;
        private readonly List<string> _downloadUrls = new List<string>();

        private string _currentLang = "tr";
        private string _targetInstallDir;
        private long _estimatedSizeBytes = 580L * 1024L * 1024L; // ~580 MB varsayilan
        private string _appVersion = "26.2";

        // Gorsel Bilesenler
        private Grid _rootGrid;
        private Border _cardBorder;
        private Canvas _animCanvas;
        private Grid _contentGrid;
        private Grid _welcomePanel;
        private Grid _progressPanel;
        private Grid _exitModalOverlay;
        private Grid _errorModalOverlay;
        private Grid _updateModalOverlay;

        // Guncelleme Modali Kontrolleri
        private TextBlock _txtUpdateTitle;
        private TextBlock _txtUpdateVersions;
        private TextBlock _txtUpdateDesc;
        private Button _btnUpdateConfirm;
        private Button _btnUpdateClean;
        private Button _btnUpdateLater;

        // Kontroller
        private TextBlock _txtTitle;
        private TextBlock _txtTagline;
        private TextBlock _txtVersion;
        private TextBlock _txtLicenseTerms;
        private TextBlock _txtDiskSpace;
        private TextBox _txtInstallDir;
        private CheckBox _chkLicense;
        private CheckBox _chkDesktopShortcut;
        private CheckBox _chkAutoLaunch;
        private Button _btnInstall;
        private Button _btnUninstall;
        private Button _btnCancel;

        // Ilerleme Kontrolleri
        private TextBlock _txtProgressStatus;
        private TextBlock _txtProgressSub;
        private TextBlock _txtProgressPercent;
        private Border _progressBarTrack;
        private Border _progressBarFill;
        private Ellipse _progressGlowBead;

        // Dil Seciciler
        private Button _btnLangTr;
        private Button _btnLangEn;
        private Button _btnLangHu;
        private Button _btnLangRu;

        // Animasyon Degiskenleri
        private readonly List<StarParticle> _stars = new List<StarParticle>();
        private readonly Random _rand = new Random();
        private double _animTime = 0.0;
        private double _animSpeed = 1.0;
        private DispatcherTimer _pollTimer;
        private double _simulatedProgress = 0.0;
        private double _targetProgress = 0.0;

        public SetupMainWindow(string[] args)
        {
            _args = args ?? new string[0];
            ExitCode = 0;

            foreach (var arg in _args)
            {
                if (arg != null && arg.IndexOf("--uninstall", StringComparison.OrdinalIgnoreCase) >= 0)
                {
                    _isUninstallMode = true;
                    break;
                }
            }

            _pluginsDir = ResolvePluginsDir();
            _cmdFile = Path.Combine(_pluginsDir, "setup-cmd.ini");
            _stageFile = Path.Combine(_pluginsDir, "setup-stage.ini");
            _metaFile = Path.Combine(_pluginsDir, "setup-meta.ini");

            ReadMetaFile();
            ResolveSystemLanguage();

            // Web yukleyici modu denetimi:
            // Eger NSIS tarafindan --pluginsdir parametresi ile cagrilmamissa
            // veya acikca --web secilmisse Web Yukleyici calisir.
            bool hasExplicitPluginsDir = false;
            bool forceOffline = false;
            bool forceWeb = false;
            foreach (var arg in _args)
            {
                if (arg != null)
                {
                    if (arg.StartsWith("--pluginsdir=", StringComparison.OrdinalIgnoreCase)) hasExplicitPluginsDir = true;
                    if (arg.IndexOf("--web", StringComparison.OrdinalIgnoreCase) >= 0) forceWeb = true;
                    if (arg.IndexOf("--offline", StringComparison.OrdinalIgnoreCase) >= 0) forceOffline = true;
                }
            }
            _isWebMode = !forceOffline && (forceWeb || !hasExplicitPluginsDir);

            InitializeWindowSettings();
            ApplyModernThemeResources();
            BuildUi();
            InitStarfield();

            CompositionTarget.Rendering += OnCompositionRendering;

            if (_isUninstallMode)
            {
                PrepareUninstallView();
            }
            else
            {
                Loaded += (s, e) =>
                {
                    DetectLocalInstallation();
                    if (_isAlreadyInstalled && !_isUninstallMode)
                    {
                        if (_chkLicense != null) _chkLicense.IsChecked = true;
                        if (_btnUninstall != null) _btnUninstall.Visibility = Visibility.Visible;
                        UpdateLocalizationStrings();
                        UpdateInstallButtonState();
                    }
                    if (_isWebMode)
                    {
                        CheckCloudflareUpdatesAsync();
                    }
                };
            }
        }

        private string ResolvePluginsDir()
        {
            // Komut satirindan --pluginsdir=... parametresi gelmisse NSIS klasorunu oku
            foreach (var arg in _args)
            {
                if (arg != null && arg.StartsWith("--pluginsdir=", StringComparison.OrdinalIgnoreCase))
                {
                    var dir = arg.Substring("--pluginsdir=".Length).Trim('"', '\'');
                    if (Directory.Exists(dir)) return dir;
                }
            }

            // Parametre yoksa Web Yukleyici modundadir; izole guvenli gecici klasor olustur
            var webTemp = Path.Combine(Path.GetTempPath(), "neptune-web-setup");
            if (!Directory.Exists(webTemp))
            {
                try { Directory.CreateDirectory(webTemp); } catch { }
            }
            return webTemp;
        }

        private void ReadMetaFile()
        {
            _targetInstallDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Programs",
                "neptune-music"
            );

            if (File.Exists(_metaFile))
            {
                try
                {
                    var lines = File.ReadAllLines(_metaFile, Encoding.UTF8);
                    foreach (var line in lines)
                    {
                        var trimmed = line.Trim();
                        if (trimmed.StartsWith("Version=", StringComparison.OrdinalIgnoreCase))
                        {
                            _appVersion = trimmed.Substring("Version=".Length).Trim();
                        }
                        else if (trimmed.StartsWith("InstDir=", StringComparison.OrdinalIgnoreCase))
                        {
                            var dir = trimmed.Substring("InstDir=".Length).Trim();
                            if (!string.IsNullOrEmpty(dir)) _targetInstallDir = dir;
                        }
                        else if (trimmed.StartsWith("EstimatedSize=", StringComparison.OrdinalIgnoreCase))
                        {
                            long szKb;
                            if (long.TryParse(trimmed.Substring("EstimatedSize=".Length).Trim(), out szKb))
                            {
                                _estimatedSizeBytes = Math.Max(100L * 1024L * 1024L, szKb * 1024L);
                            }
                        }
                    }
                }
                catch { }
            }
        }

        private void ResolveSystemLanguage()
        {
            var culture = CultureInfo.CurrentUICulture;
            var name = culture.Name.ToLowerInvariant();
            var two = culture.TwoLetterISOLanguageName.ToLowerInvariant();

            if (two == "tr" || two == "az") _currentLang = "tr";
            else if (two == "hu") _currentLang = "hu";
            else if (two == "ru" || two == "uk" || two == "be") _currentLang = "ru";
            else _currentLang = "en";
        }

        private void InitializeWindowSettings()
        {
            Title = "Neptune Music Kurulumu";
            Width = 740;
            Height = 540;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            WindowStyle = WindowStyle.None;
            AllowsTransparency = true;
            Background = Brushes.Transparent;
            ResizeMode = ResizeMode.NoResize;

            KeyDown += (s, e) =>
            {
                if (e.Key == Key.Escape)
                {
                    if (_updateModalOverlay != null && _updateModalOverlay.Visibility == Visibility.Visible)
                    {
                        HideUpdateModal();
                    }
                    else if (_exitModalOverlay != null && _exitModalOverlay.Visibility == Visibility.Visible)
                    {
                        HideExitModal();
                    }
                    else
                    {
                        ShowExitModal();
                    }
                }
            };

            Closed += (s, e) =>
            {
                if (!File.Exists(_cmdFile))
                {
                    try
                    {
                        File.WriteAllText(_cmdFile, "[Setup]" + Environment.NewLine + "cmd=abort" + Environment.NewLine, new UTF8Encoding(false));
                    }
                    catch { }
                }
            };
        }

        private void ApplyModernThemeResources()
        {
            string xaml = @"
<ResourceDictionary xmlns=""http://schemas.microsoft.com/winfx/2006/xaml/presentation""
                    xmlns:x=""http://schemas.microsoft.com/winfx/2006/xaml"">

    <Style x:Key=""ModernScrollThumb"" TargetType=""{x:Type Thumb}"">
        <Setter Property=""SnapsToDevicePixels"" Value=""True""/>
        <Setter Property=""OverridesDefaultStyle"" Value=""True""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""{x:Type Thumb}"">
                    <Border Background=""#334155"" CornerRadius=""3"" Margin=""1,0,1,0"" Opacity=""0.75""/>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <Style TargetType=""{x:Type ScrollBar}"">
        <Setter Property=""SnapsToDevicePixels"" Value=""True""/>
        <Setter Property=""OverridesDefaultStyle"" Value=""True""/>
        <Style.Triggers>
            <Trigger Property=""Orientation"" Value=""Vertical"">
                <Setter Property=""Width"" Value=""8""/>
                <Setter Property=""Template"">
                    <Setter.Value>
                        <ControlTemplate TargetType=""{x:Type ScrollBar}"">
                            <Grid Background=""Transparent"">
                                <Track x:Name=""PART_Track"" IsDirectionReversed=""True"">
                                    <Track.Thumb>
                                        <Thumb Style=""{StaticResource ModernScrollThumb}""/>
                                    </Track.Thumb>
                                </Track>
                            </Grid>
                        </ControlTemplate>
                    </Setter.Value>
                </Setter>
            </Trigger>
        </Style.Triggers>
    </Style>

    <Style TargetType=""{x:Type CheckBox}"">
        <Setter Property=""Foreground"" Value=""#94a3b8""/>
        <Setter Property=""Cursor"" Value=""Hand""/>
        <Setter Property=""SnapsToDevicePixels"" Value=""True""/>
        <Setter Property=""OverridesDefaultStyle"" Value=""True""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""{x:Type CheckBox}"">
                    <StackPanel Orientation=""Horizontal"" VerticalAlignment=""Center"">
                        <Border x:Name=""Box"" Width=""16"" Height=""16"" CornerRadius=""4""
                                Background=""#111827"" BorderBrush=""#374151"" BorderThickness=""1""
                                VerticalAlignment=""Center"" Margin=""0,0,8,0"">
                            <Path x:Name=""Check"" Data=""M 3 8 L 6 11 L 13 3""
                                  Stroke=""#38bdf8"" StrokeThickness=""2"" StrokeStartLineCap=""Round"" StrokeEndLineCap=""Round""
                                  Visibility=""Collapsed""/>
                        </Border>
                        <ContentPresenter VerticalAlignment=""Center""/>
                    </StackPanel>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsChecked"" Value=""True"">
                            <Setter TargetName=""Check"" Property=""Visibility"" Value=""Visible""/>
                            <Setter TargetName=""Box"" Property=""Background"" Value=""#0f172a""/>
                            <Setter TargetName=""Box"" Property=""BorderBrush"" Value=""#38bdf8""/>
                        </Trigger>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""Box"" Property=""BorderBrush"" Value=""#38bdf8""/>
                            <Setter Property=""Foreground"" Value=""#f8fafc""/>
                        </Trigger>
                        <Trigger Property=""IsEnabled"" Value=""False"">
                            <Setter Property=""Opacity"" Value=""0.45""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

    <Style TargetType=""{x:Type Button}"">
        <Setter Property=""SnapsToDevicePixels"" Value=""True""/>
        <Setter Property=""OverridesDefaultStyle"" Value=""True""/>
        <Setter Property=""Template"">
            <Setter.Value>
                <ControlTemplate TargetType=""{x:Type Button}"">
                    <Border x:Name=""BtnBorder""
                            Background=""{TemplateBinding Background}""
                            BorderBrush=""{TemplateBinding BorderBrush}""
                            BorderThickness=""{TemplateBinding BorderThickness}""
                            CornerRadius=""6""
                            Padding=""{TemplateBinding Padding}"">
                        <ContentPresenter HorizontalAlignment=""Center"" VerticalAlignment=""Center""/>
                    </Border>
                    <ControlTemplate.Triggers>
                        <Trigger Property=""IsMouseOver"" Value=""True"">
                            <Setter TargetName=""BtnBorder"" Property=""Opacity"" Value=""0.9""/>
                        </Trigger>
                        <Trigger Property=""IsPressed"" Value=""True"">
                            <Setter TargetName=""BtnBorder"" Property=""Opacity"" Value=""0.75""/>
                        </Trigger>
                        <Trigger Property=""IsEnabled"" Value=""False"">
                            <Setter TargetName=""BtnBorder"" Property=""Opacity"" Value=""0.4""/>
                        </Trigger>
                    </ControlTemplate.Triggers>
                </ControlTemplate>
            </Setter.Value>
        </Setter>
    </Style>

</ResourceDictionary>";

            try
            {
                var dict = (ResourceDictionary)System.Windows.Markup.XamlReader.Parse(xaml);
                Resources.MergedDictionaries.Add(dict);
            }
            catch { }
        }

        private void BuildUi()
        {
            _rootGrid = new Grid
            {
                Margin = new Thickness(16)
            };

            _cardBorder = new Border
            {
                CornerRadius = new CornerRadius(16),
                Background = new LinearGradientBrush(
                    Color.FromRgb(7, 10, 18),
                    Color.FromRgb(11, 17, 32),
                    90.0
                ),
                BorderBrush = new SolidColorBrush(Color.FromArgb(95, 56, 189, 248)),
                BorderThickness = new Thickness(1.2),
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(0, 0, 0),
                    BlurRadius = 28,
                    ShadowDepth = 6,
                    Opacity = 0.85
                }
            };

            var mainContainer = new Grid
            {
                ClipToBounds = true
            };
            _cardBorder.Child = mainContainer;

            // 1. Canli Animasyon Katmani (Yildizlar, Gezegen, Spektrum)
            _animCanvas = new Canvas
            {
                IsHitTestVisible = false
            };
            mainContainer.Children.Add(_animCanvas);

            // 2. Cerceve Icerigi
            var frameGrid = new Grid();
            frameGrid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(64) }); // Baslik Alani
            frameGrid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) }); // Govde Alani
            mainContainer.Children.Add(frameGrid);

            // Baslik ve Surukleme Cubugu
            var titleBar = BuildTitleBar();
            Grid.SetRow(titleBar, 0);
            frameGrid.Children.Add(titleBar);

            // Govde Panelleri Grid'i
            _contentGrid = new Grid();
            Grid.SetRow(_contentGrid, 1);
            frameGrid.Children.Add(_contentGrid);

            // Sahne 1: Karsilama ve Sozlesme Paneli
            _welcomePanel = BuildWelcomePanel();
            _contentGrid.Children.Add(_welcomePanel);

            // Sahne 2: Canli Ilerleme Paneli
            _progressPanel = BuildProgressPanel();
            _progressPanel.Visibility = Visibility.Collapsed;
            _contentGrid.Children.Add(_progressPanel);

            // Pencere Ici Cikis Onay Modali
            _exitModalOverlay = BuildExitModalOverlay();
            mainContainer.Children.Add(_exitModalOverlay);

            // Pencere Ici Hata Modali
            _errorModalOverlay = BuildErrorModalOverlay();
            mainContainer.Children.Add(_errorModalOverlay);

            // Pencere Ici Guncelleme Onay Modali
            _updateModalOverlay = BuildUpdateModalOverlay();
            mainContainer.Children.Add(_updateModalOverlay);

            _rootGrid.Children.Add(_cardBorder);
            Content = _rootGrid;

            UpdateLocalizationStrings();
            UpdateDiskSpaceBadge();
        }

        private Grid BuildTitleBar()
        {
            var grid = new Grid
            {
                Background = new SolidColorBrush(Color.FromArgb(90, 15, 23, 42))
            };
            grid.MouseLeftButtonDown += (s, e) =>
            {
                if (e.ButtonState == MouseButtonState.Pressed)
                {
                    DragMove();
                }
            };

            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(72) }); // Gezegen Ikon Boslugu
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) }); // Baslik Metinleri
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto }); // Dil Butonlari ve Kapatma

            var titleStack = new StackPanel
            {
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(4, 0, 0, 0)
            };

            var brandRow = new StackPanel { Orientation = Orientation.Horizontal };
            _txtTitle = new TextBlock
            {
                Text = "Neptune Music",
                FontSize = 17,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 250, 252))
            };
            brandRow.Children.Add(_txtTitle);

            _txtVersion = new TextBlock
            {
                Text = "v" + _appVersion,
                FontSize = 11,
                FontWeight = FontWeights.SemiBold,
                Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248)),
                Background = new SolidColorBrush(Color.FromArgb(40, 56, 189, 248)),
                Padding = new Thickness(6, 2, 6, 2),
                Margin = new Thickness(10, 2, 0, 0),
                VerticalAlignment = VerticalAlignment.Center
            };
            var verBorder = new Border
            {
                CornerRadius = new CornerRadius(8),
                BorderBrush = new SolidColorBrush(Color.FromArgb(80, 56, 189, 248)),
                BorderThickness = new Thickness(1),
                Child = _txtVersion
            };
            brandRow.Children.Add(verBorder);
            titleStack.Children.Add(brandRow);

            _txtTagline = new TextBlock
            {
                Text = "Yeni Nesil Masaüstü Medya ve Müzik Stüdyosu",
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Margin = new Thickness(0, 2, 0, 0)
            };
            titleStack.Children.Add(_txtTagline);

            Grid.SetColumn(titleStack, 1);
            grid.Children.Add(titleStack);

            // Sag bolum: Dil seciciler ve Kapatma
            var rightStack = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 14, 0)
            };

            var langContainer = new Border
            {
                CornerRadius = new CornerRadius(14),
                Background = new SolidColorBrush(Color.FromArgb(90, 15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(60, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(2),
                Margin = new Thickness(0, 0, 14, 0)
            };
            var langStack = new StackPanel { Orientation = Orientation.Horizontal };

            _btnLangTr = CreateLangPillButton("TR", () => SetLanguage("tr"));
            _btnLangEn = CreateLangPillButton("EN", () => SetLanguage("en"));
            _btnLangHu = CreateLangPillButton("HU", () => SetLanguage("hu"));
            _btnLangRu = CreateLangPillButton("RU", () => SetLanguage("ru"));

            langStack.Children.Add(_btnLangTr);
            langStack.Children.Add(_btnLangEn);
            langStack.Children.Add(_btnLangHu);
            langStack.Children.Add(_btnLangRu);
            langContainer.Child = langStack;
            rightStack.Children.Add(langContainer);

            // Kapatma Butonu
            var btnClose = new Button
            {
                Content = "X",
                Width = 32,
                Height = 32,
                FontSize = 14,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Background = Brushes.Transparent,
                BorderBrush = Brushes.Transparent,
                Cursor = Cursors.Hand
            };
            var btnCloseBorder = new Border
            {
                CornerRadius = new CornerRadius(8),
                Child = btnClose
            };
            btnClose.MouseEnter += (s, e) =>
            {
                btnClose.Background = new SolidColorBrush(Color.FromArgb(60, 239, 68, 68));
                btnClose.Foreground = new SolidColorBrush(Color.FromRgb(248, 113, 113));
            };
            btnClose.MouseLeave += (s, e) =>
            {
                btnClose.Background = Brushes.Transparent;
                btnClose.Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184));
            };
            btnClose.Click += (s, e) => ShowExitModal();

            rightStack.Children.Add(btnCloseBorder);

            Grid.SetColumn(rightStack, 2);
            grid.Children.Add(rightStack);

            return grid;
        }

        private Button CreateLangPillButton(string label, Action onClick)
        {
            var btn = new Button
            {
                Content = label,
                Width = 28,
                Height = 22,
                FontSize = 10,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Background = Brushes.Transparent,
                BorderBrush = Brushes.Transparent,
                Cursor = Cursors.Hand
            };
            btn.Click += (s, e) => onClick();
            return btn;
        }

        private Grid BuildWelcomePanel()
        {
            var grid = new Grid
            {
                Margin = new Thickness(24, 12, 24, 20)
            };
            grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) }); // Sozlesme Kutusu
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Disk & Konum Satiri
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Secenekler (Checkbox'lar)
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Aksiyon Butonlari

            // 1. Sozlesme Kart Kutusu
            var licenseBorder = new Border
            {
                CornerRadius = new CornerRadius(10),
                Background = new SolidColorBrush(Color.FromArgb(160, 5, 8, 17)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(90, 30, 41, 59)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(14, 12, 14, 12),
                Margin = new Thickness(0, 0, 0, 12)
            };

            var scroll = new ScrollViewer
            {
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled
            };

            _txtLicenseTerms = new TextBlock
            {
                Foreground = new SolidColorBrush(Color.FromRgb(203, 213, 225)),
                FontSize = 11.5,
                LineHeight = 18,
                TextWrapping = TextWrapping.Wrap
            };
            scroll.Content = _txtLicenseTerms;
            licenseBorder.Child = scroll;
            Grid.SetRow(licenseBorder, 0);
            grid.Children.Add(licenseBorder);

            // 2. Disk & Kurulum Konumu Bilgisi
            var diskRow = new Grid
            {
                Margin = new Thickness(0, 0, 0, 10)
            };
            diskRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            diskRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _txtDiskSpace = new TextBlock
            {
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248)),
                VerticalAlignment = VerticalAlignment.Center
            };
            diskRow.Children.Add(_txtDiskSpace);

            var dirStack = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                HorizontalAlignment = HorizontalAlignment.Right
            };
            _txtInstallDir = new TextBox
            {
                Text = _targetInstallDir,
                FontSize = 11,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Background = new SolidColorBrush(Color.FromArgb(80, 15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(70, 51, 65, 85)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(8, 3, 8, 3),
                IsReadOnly = true,
                MaxWidth = 280,
                Margin = new Thickness(0, 0, 6, 0)
            };
            dirStack.Children.Add(_txtInstallDir);

            var btnBrowse = new Button
            {
                Content = "...",
                Width = 28,
                Height = 24,
                FontSize = 11,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(241, 245, 249)),
                Background = new SolidColorBrush(Color.FromArgb(100, 30, 41, 59)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(80, 51, 65, 85)),
                Cursor = Cursors.Hand
            };
            btnBrowse.Click += (s, e) =>
            {
                using (var fbd = new FolderBrowserDialog())
                {
                    fbd.Description = "Neptune Music Kurulum Klasörünü Seçin";
                    fbd.SelectedPath = _targetInstallDir;
                    if (fbd.ShowDialog() == System.Windows.Forms.DialogResult.OK)
                    {
                        _targetInstallDir = fbd.SelectedPath;
                        _txtInstallDir.Text = _targetInstallDir;
                        UpdateDiskSpaceBadge();
                    }
                }
            };
            dirStack.Children.Add(btnBrowse);

            Grid.SetColumn(dirStack, 1);
            diskRow.Children.Add(dirStack);

            Grid.SetRow(diskRow, 1);
            grid.Children.Add(diskRow);

            // 3. Secenekler
            var optionsStack = new StackPanel
            {
                Margin = new Thickness(0, 0, 0, 14)
            };

            _chkLicense = new CheckBox
            {
                Content = "Yasal bilgilendirme ve kullanım şartlarını okudum, kabul ediyorum.",
                FontSize = 12,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 250, 252)),
                Cursor = Cursors.Hand,
                IsChecked = false
            };
            _chkLicense.Checked += (s, e) => UpdateInstallButtonState();
            _chkLicense.Unchecked += (s, e) => UpdateInstallButtonState();
            optionsStack.Children.Add(_chkLicense);

            var subOptionsRow = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Margin = new Thickness(0, 6, 0, 0)
            };

            _chkDesktopShortcut = new CheckBox
            {
                Content = "Masaüstü kısayolu oluştur",
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                IsChecked = true,
                Cursor = Cursors.Hand,
                Margin = new Thickness(0, 0, 20, 0)
            };
            subOptionsRow.Children.Add(_chkDesktopShortcut);

            _chkAutoLaunch = new CheckBox
            {
                Content = "Kurulum tamamlandığında Neptune Music'i başlat",
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                IsChecked = true,
                Cursor = Cursors.Hand
            };
            subOptionsRow.Children.Add(_chkAutoLaunch);
            optionsStack.Children.Add(subOptionsRow);

            Grid.SetRow(optionsStack, 2);
            grid.Children.Add(optionsStack);

            // 4. Aksiyon Butonlari
            var actionGrid = new Grid();
            actionGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            actionGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            actionGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _btnCancel = new Button
            {
                Content = "Vazgeç",
                Width = 100,
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Background = new SolidColorBrush(Color.FromArgb(70, 15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(90, 51, 65, 85)),
                BorderThickness = new Thickness(1),
                Cursor = Cursors.Hand
            };
            _btnCancel.Click += (s, e) =>
            {
                if (_isUninstallActive)
                {
                    SwitchBackFromUninstallView();
                }
                else
                {
                    ShowExitModal();
                }
            };
            Grid.SetColumn(_btnCancel, 0);
            actionGrid.Children.Add(_btnCancel);

            var rightActionsStack = new StackPanel
            {
                Orientation = Orientation.Horizontal
            };

            _btnUninstall = new Button
            {
                Content = "Uygulamayı Kaldır",
                Width = 136,
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(244, 63, 94)),
                Background = new SolidColorBrush(Color.FromArgb(60, 76, 5, 25)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(100, 225, 29, 72)),
                BorderThickness = new Thickness(1),
                Margin = new Thickness(0, 0, 10, 0),
                Cursor = Cursors.Hand,
                Visibility = Visibility.Collapsed
            };
            _btnUninstall.Click += (s, e) => SwitchToUninstallView();
            rightActionsStack.Children.Add(_btnUninstall);

            _btnInstall = new Button
            {
                Content = "Kurulumu Başlat",
                Width = 160,
                Height = 36,
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = new SolidColorBrush(Color.FromRgb(100, 116, 139)),
                Background = new SolidColorBrush(Color.FromArgb(90, 30, 41, 59)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(80, 51, 65, 85)),
                BorderThickness = new Thickness(1),
                IsEnabled = false,
                Cursor = Cursors.No
            };
            _btnInstall.Click += (s, e) => StartInstallation();
            rightActionsStack.Children.Add(_btnInstall);

            Grid.SetColumn(rightActionsStack, 2);
            actionGrid.Children.Add(rightActionsStack);

            Grid.SetRow(actionGrid, 3);
            grid.Children.Add(actionGrid);

            return grid;
        }

        private Grid BuildProgressPanel()
        {
            var grid = new Grid
            {
                Margin = new Thickness(36, 40, 36, 40)
            };
            grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Yuzde ve Durum
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Ilerleme Cubugu
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Alt Aciklama
            grid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto }); // Lowwyn Alintisi
            grid.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });

            // Durum Basligi ve Yuzde
            var statusRow = new Grid
            {
                Margin = new Thickness(0, 0, 0, 10)
            };
            statusRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            statusRow.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _txtProgressStatus = new TextBlock
            {
                Text = "Neptune Music Kuruluyor...",
                FontSize = 15,
                FontWeight = FontWeights.SemiBold,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 250, 252))
            };
            statusRow.Children.Add(_txtProgressStatus);

            _txtProgressPercent = new TextBlock
            {
                Text = "%0",
                FontSize = 15,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248))
            };
            Grid.SetColumn(_txtProgressPercent, 1);
            statusRow.Children.Add(_txtProgressPercent);

            Grid.SetRow(statusRow, 1);
            grid.Children.Add(statusRow);

            // Modern Pariltili Ilerleme Cubugu
            _progressBarTrack = new Border
            {
                Height = 14,
                CornerRadius = new CornerRadius(7),
                Background = new SolidColorBrush(Color.FromArgb(160, 15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(90, 56, 189, 248)),
                BorderThickness = new Thickness(1),
                ClipToBounds = true
            };

            var barCanvas = new Grid();

            _progressBarFill = new Border
            {
                HorizontalAlignment = HorizontalAlignment.Left,
                Width = 0,
                CornerRadius = new CornerRadius(6),
                Background = new LinearGradientBrush(
                    new GradientStopCollection
                    {
                        new GradientStop(Color.FromRgb(6, 182, 212), 0.0),
                        new GradientStop(Color.FromRgb(56, 189, 248), 0.6),
                        new GradientStop(Color.FromRgb(99, 102, 241), 1.0)
                    },
                    new Point(0, 0.5),
                    new Point(1, 0.5)
                )
            };
            barCanvas.Children.Add(_progressBarFill);

            _progressGlowBead = new Ellipse
            {
                Width = 10,
                Height = 10,
                Fill = Brushes.White,
                HorizontalAlignment = HorizontalAlignment.Left,
                Margin = new Thickness(-5, 0, 0, 0),
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(56, 189, 248),
                    BlurRadius = 12,
                    ShadowDepth = 0,
                    Opacity = 0.95
                }
            };
            barCanvas.Children.Add(_progressGlowBead);

            _progressBarTrack.Child = barCanvas;
            Grid.SetRow(_progressBarTrack, 2);
            grid.Children.Add(_progressBarTrack);

            _txtProgressSub = new TextBlock
            {
                Text = "Bileşenler ve ses motoru paketi açılıyor...",
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Margin = new Thickness(0, 10, 0, 0)
            };
            Grid.SetRow(_txtProgressSub, 3);
            grid.Children.Add(_txtProgressSub);

            var txtQuote = new TextBlock
            {
                Text = "\"Lowwynin Kalemini Kırdılar.\"",
                FontSize = 13.5,
                FontWeight = FontWeights.SemiBold,
                FontStyle = FontStyles.Italic,
                Foreground = new SolidColorBrush(Color.FromArgb(235, 56, 189, 248)),
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 32, 0, 0),
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(56, 189, 248),
                    BlurRadius = 18,
                    ShadowDepth = 0,
                    Opacity = 0.75
                }
            };
            Grid.SetRow(txtQuote, 4);
            grid.Children.Add(txtQuote);

            return grid;
        }

        private Grid BuildExitModalOverlay()
        {
            var overlay = new Grid
            {
                Background = new SolidColorBrush(Color.FromArgb(200, 3, 7, 18)),
                Visibility = Visibility.Collapsed,
                Opacity = 0.0
            };

            var modalBorder = new Border
            {
                Width = 440,
                CornerRadius = new CornerRadius(14),
                Background = new SolidColorBrush(Color.FromRgb(15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(120, 245, 158, 11)),
                BorderThickness = new Thickness(1.2),
                Padding = new Thickness(24),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(0, 0, 0),
                    BlurRadius = 32,
                    ShadowDepth = 4,
                    Opacity = 0.9
                }
            };

            var stack = new StackPanel();

            // Ikon Rozeti (Kehribar neon kalkan)
            var badgeBorder = new Border
            {
                Width = 46,
                Height = 46,
                CornerRadius = new CornerRadius(23),
                Background = new SolidColorBrush(Color.FromArgb(40, 245, 158, 11)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(120, 245, 158, 11)),
                BorderThickness = new Thickness(1.5),
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 0, 0, 14)
            };
            var txtExclamation = new TextBlock
            {
                Text = "!",
                FontSize = 24,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(251, 191, 36)),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center
            };
            badgeBorder.Child = txtExclamation;
            stack.Children.Add(badgeBorder);

            var txtExitTitle = new TextBlock
            {
                Name = "txtExitTitle",
                Text = "Kurulumdan Çıkılsın mı?",
                FontSize = 16,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 250, 252)),
                TextAlignment = TextAlignment.Center,
                Margin = new Thickness(0, 0, 0, 8)
            };
            stack.Children.Add(txtExitTitle);

            var txtExitDesc = new TextBlock
            {
                Name = "txtExitDesc",
                Text = "Kurulum henüz tamamlanmadı. Şimdi çıkarsanız Neptune Music bilgisayarınıza yüklenmeyecektir.",
                FontSize = 12,
                LineHeight = 17,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                TextAlignment = TextAlignment.Center,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 20)
            };
            stack.Children.Add(txtExitDesc);

            var btnRow = new Grid();
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(12) });
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            var btnStay = new Button
            {
                Content = "Kuruluma Dön",
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = Brushes.White,
                Background = new LinearGradientBrush(
                    Color.FromRgb(2, 132, 199),
                    Color.FromRgb(37, 99, 235),
                    90.0
                ),
                BorderBrush = new SolidColorBrush(Color.FromArgb(80, 56, 189, 248)),
                Cursor = Cursors.Hand
            };
            btnStay.Click += (s, e) => HideExitModal();
            Grid.SetColumn(btnStay, 0);
            btnRow.Children.Add(btnStay);

            var btnAbort = new Button
            {
                Content = "Kurulumu İptal Et",
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 113, 113)),
                Background = new SolidColorBrush(Color.FromArgb(50, 239, 68, 68)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(90, 239, 68, 68)),
                BorderThickness = new Thickness(1),
                Cursor = Cursors.Hand
            };
            btnAbort.Click += (s, e) => ConfirmAbort();
            Grid.SetColumn(btnAbort, 2);
            btnRow.Children.Add(btnAbort);

            stack.Children.Add(btnRow);
            modalBorder.Child = stack;
            overlay.Children.Add(modalBorder);

            return overlay;
        }

        private Grid BuildErrorModalOverlay()
        {
            var overlay = new Grid
            {
                Background = new SolidColorBrush(Color.FromArgb(220, 3, 7, 18)),
                Visibility = Visibility.Collapsed,
                Opacity = 0.0
            };

            var modalBorder = new Border
            {
                Width = 460,
                CornerRadius = new CornerRadius(14),
                Background = new SolidColorBrush(Color.FromRgb(15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(160, 244, 63, 94)),
                BorderThickness = new Thickness(1.2),
                Padding = new Thickness(24),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(0, 0, 0),
                    BlurRadius = 32,
                    ShadowDepth = 4,
                    Opacity = 0.95
                }
            };

            var stack = new StackPanel();

            var badgeBorder = new Border
            {
                Width = 46,
                Height = 46,
                CornerRadius = new CornerRadius(23),
                Background = new SolidColorBrush(Color.FromArgb(40, 244, 63, 94)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(140, 244, 63, 94)),
                BorderThickness = new Thickness(1.5),
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 0, 0, 14)
            };
            var txtCross = new TextBlock
            {
                Text = "X",
                FontSize = 20,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(251, 113, 133)),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center
            };
            badgeBorder.Child = txtCross;
            stack.Children.Add(badgeBorder);

            var txtErrorTitle = new TextBlock
            {
                Name = "txtErrorTitle",
                Text = "Kurulum Hatası",
                FontSize = 16,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 250, 252)),
                TextAlignment = TextAlignment.Center,
                Margin = new Thickness(0, 0, 0, 8)
            };
            stack.Children.Add(txtErrorTitle);

            var txtErrorDesc = new TextBlock
            {
                Name = "txtErrorDesc",
                Text = "Kurulum sırasında bir dosya yazma veya erişim hatası oluştu.",
                FontSize = 12,
                LineHeight = 17,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                TextAlignment = TextAlignment.Center,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 16)
            };
            stack.Children.Add(txtErrorDesc);

            var btnRow = new Grid();
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(12) });
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            var btnRetry = new Button
            {
                Content = "Yeniden Dene",
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = Brushes.White,
                Background = new LinearGradientBrush(
                    Color.FromRgb(2, 132, 199),
                    Color.FromRgb(37, 99, 235),
                    90.0
                ),
                BorderBrush = new SolidColorBrush(Color.FromArgb(80, 56, 189, 248)),
                Cursor = Cursors.Hand
            };
            btnRetry.Click += (s, e) =>
            {
                HideErrorModal();
                StartInstallation();
            };
            Grid.SetColumn(btnRetry, 0);
            btnRow.Children.Add(btnRetry);

            var btnClose = new Button
            {
                Content = "Kapat",
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(203, 213, 225)),
                Background = new SolidColorBrush(Color.FromArgb(60, 30, 41, 59)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(80, 51, 65, 85)),
                BorderThickness = new Thickness(1),
                Cursor = Cursors.Hand
            };
            btnClose.Click += (s, e) => ConfirmAbort();
            Grid.SetColumn(btnClose, 2);
            btnRow.Children.Add(btnClose);

            stack.Children.Add(btnRow);
            modalBorder.Child = stack;
            overlay.Children.Add(modalBorder);

            return overlay;
        }

        
        private Grid BuildUpdateModalOverlay()
        {
            var overlay = new Grid
            {
                Background = new SolidColorBrush(Color.FromArgb(225, 3, 7, 18)),
                Visibility = Visibility.Collapsed,
                Opacity = 0.0
            };

            var modalBorder = new Border
            {
                Width = 510,
                CornerRadius = new CornerRadius(14),
                Background = new SolidColorBrush(Color.FromRgb(15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(180, 56, 189, 248)),
                BorderThickness = new Thickness(1.4),
                Padding = new Thickness(26),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(56, 189, 248),
                    BlurRadius = 36,
                    ShadowDepth = 0,
                    Opacity = 0.5
                }
            };

            var stack = new StackPanel();

            // Kozmik Yukari Ok / Guncelleme Rozeti
            var badgeBorder = new Border
            {
                Width = 46,
                Height = 46,
                CornerRadius = new CornerRadius(23),
                Background = new SolidColorBrush(Color.FromArgb(45, 56, 189, 248)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(160, 56, 189, 248)),
                BorderThickness = new Thickness(1.5),
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 0, 0, 14)
            };
            var txtArrow = new TextBlock
            {
                Text = "^",
                FontSize = 26,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248)),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 4, 0, 0)
            };
            badgeBorder.Child = txtArrow;
            stack.Children.Add(badgeBorder);

            _txtUpdateTitle = new TextBlock
            {
                Text = "Yeni Sürüm Tespit Edildi",
                FontSize = 17,
                FontWeight = FontWeights.Bold,
                Foreground = new SolidColorBrush(Color.FromRgb(248, 250, 252)),
                TextAlignment = TextAlignment.Center,
                Margin = new Thickness(0, 0, 0, 10)
            };
            stack.Children.Add(_txtUpdateTitle);

            // Surum Karsilastirma Rozeti (Mevcut -> Yeni)
            var versionsBadge = new Border
            {
                CornerRadius = new CornerRadius(8),
                Background = new SolidColorBrush(Color.FromArgb(90, 15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(90, 56, 189, 248)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(16, 7, 16, 7),
                HorizontalAlignment = HorizontalAlignment.Center,
                Margin = new Thickness(0, 0, 0, 14)
            };
            _txtUpdateVersions = new TextBlock
            {
                Text = "Kurulu: v...  ->  Yeni: v...",
                FontSize = 13,
                FontWeight = FontWeights.SemiBold,
                Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248)),
                TextAlignment = TextAlignment.Center
            };
            versionsBadge.Child = _txtUpdateVersions;
            stack.Children.Add(versionsBadge);

            _txtUpdateDesc = new TextBlock
            {
                Text = "Neptune Music'in en yeni sürümü Cloudflare R2 sunucularında hazır. Tüm müzik arşiviniz, çalma listeleriniz ve tercihleriniz korunarak güncellensin mi?",
                FontSize = 12,
                LineHeight = 18,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                TextAlignment = TextAlignment.Center,
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 22)
            };
            stack.Children.Add(_txtUpdateDesc);

            // Aksiyon Butonlari
            var btnRow = new Grid();
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.3, GridUnitType.Star) }); // Simdi Guncelle
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(10) });
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.0, GridUnitType.Star) }); // Temiz Kurulum
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(10) });
            btnRow.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(0.8, GridUnitType.Star) }); // Daha Sonra

            _btnUpdateConfirm = new Button
            {
                Content = "Şimdi Güncelle",
                Height = 36,
                FontSize = 12.5,
                FontWeight = FontWeights.SemiBold,
                Foreground = Brushes.White,
                Background = new LinearGradientBrush(
                    Color.FromRgb(2, 132, 199),
                    Color.FromRgb(37, 99, 235),
                    90.0
                ),
                BorderBrush = new SolidColorBrush(Color.FromArgb(120, 56, 189, 248)),
                Cursor = Cursors.Hand
            };
            _btnUpdateConfirm.Click += (s, e) =>
            {
                HideUpdateModal();
                _isUpdateMode = true;
                _chkLicense.IsChecked = true;
                StartInstallation();
            };
            Grid.SetColumn(_btnUpdateConfirm, 0);
            btnRow.Children.Add(_btnUpdateConfirm);

            _btnUpdateClean = new Button
            {
                Content = "Temiz Kurulum",
                Height = 36,
                FontSize = 11.5,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(203, 213, 225)),
                Background = new SolidColorBrush(Color.FromArgb(70, 30, 41, 59)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(90, 51, 65, 85)),
                BorderThickness = new Thickness(1),
                Cursor = Cursors.Hand
            };
            _btnUpdateClean.Click += (s, e) =>
            {
                HideUpdateModal();
                _isUpdateMode = false;
                _chkLicense.IsChecked = true;
            };
            Grid.SetColumn(_btnUpdateClean, 2);
            btnRow.Children.Add(_btnUpdateClean);

            _btnUpdateLater = new Button
            {
                Content = "Daha Sonra",
                Height = 36,
                FontSize = 11.5,
                FontWeight = FontWeights.Medium,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Background = new SolidColorBrush(Color.FromArgb(50, 15, 23, 42)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(70, 51, 65, 85)),
                BorderThickness = new Thickness(1),
                Cursor = Cursors.Hand
            };
            _btnUpdateLater.Click += (s, e) => HideUpdateModal();
            Grid.SetColumn(_btnUpdateLater, 4);
            btnRow.Children.Add(_btnUpdateLater);

            stack.Children.Add(btnRow);
            modalBorder.Child = stack;
            overlay.Children.Add(modalBorder);

            return overlay;
        }

        private void ShowUpdateModal()
        {
            _txtUpdateVersions.Text = string.Format("Kurulu: v{0}  ->  Yeni: v{1}", _localInstalledVersion, _remoteVersion);
            UpdateModalLocalizationStrings();
            _updateModalOverlay.Visibility = Visibility.Visible;
            var anim = new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(200));
            _updateModalOverlay.BeginAnimation(OpacityProperty, anim);
        }

        private void HideUpdateModal()
        {
            var anim = new DoubleAnimation(1.0, 0.0, TimeSpan.FromMilliseconds(150));
            anim.Completed += (s, e) => _updateModalOverlay.Visibility = Visibility.Collapsed;
            _updateModalOverlay.BeginAnimation(OpacityProperty, anim);
        }

        private void UpdateModalLocalizationStrings()
        {
            if (_txtUpdateTitle == null) return;

            switch (_currentLang)
            {
                case "en":
                    _txtUpdateTitle.Text = "New Version Available";
                    _txtUpdateVersions.Text = string.Format("Installed: v{0}  ->  New: v{1}", _localInstalledVersion, _remoteVersion);
                    _txtUpdateDesc.Text = "The latest version of Neptune Music is ready on Cloudflare R2. Would you like to update preserving your entire music library, playlists, and settings?";
                    _btnUpdateConfirm.Content = "Update Now";
                    _btnUpdateClean.Content = "Clean Install";
                    _btnUpdateLater.Content = "Later";
                    break;

                case "hu":
                    _txtUpdateTitle.Text = "Új Verzió Érhető El";
                    _txtUpdateVersions.Text = string.Format("Telepített: v{0}  ->  Új: v{1}", _localInstalledVersion, _remoteVersion);
                    _txtUpdateDesc.Text = "A Neptune Music legújabb verziója elérhető a Cloudflare R2 szervereken. Szeretné frissíteni zenei könyvtára, lejátszási listái és beállításai megőrzésével?";
                    _btnUpdateConfirm.Content = "Frissítés Most";
                    _btnUpdateClean.Content = "Tiszta telepítés";
                    _btnUpdateLater.Content = "Később";
                    break;

                case "ru":
                    _txtUpdateTitle.Text = "Доступна новая версия";
                    _txtUpdateVersions.Text = string.Format("Установлено: v{0}  ->  Новая: v{1}", _localInstalledVersion, _remoteVersion);
                    _txtUpdateDesc.Text = "Новая версия Neptune Music доступна на Cloudflare R2. Обновить приложение с сохранением медиатеки, плейлистов и настроек?";
                    _btnUpdateConfirm.Content = "Обновить сейчас";
                    _btnUpdateClean.Content = "Чистая установка";
                    _btnUpdateLater.Content = "Позже";
                    break;

                default: // tr
                    _txtUpdateTitle.Text = "Yeni Sürüm Tespit Edildi";
                    _txtUpdateVersions.Text = string.Format("Kurulu: v{0}  ->  Yeni: v{1}", _localInstalledVersion, _remoteVersion);
                    _txtUpdateDesc.Text = "Neptune Music'in en yeni sürümü Cloudflare R2 sunucularında hazır. Tüm müzik arşiviniz, çalma listeleriniz ve tercihleriniz korunarak güncellensin mi?";
                    _btnUpdateConfirm.Content = "Şimdi Güncelle";
                    _btnUpdateClean.Content = "Temiz Kurulum";
                    _btnUpdateLater.Content = "Daha Sonra";
                    break;
            }
        }

        private void DetectLocalInstallation()
        {
            try
            {
                string detectedVersion = null;
                string detectedLocation = null;

                // 1. Kayit defterinden kontrol et (en guvenilir gercek surum bilgisi buradadir)
                try
                {
                    using (var key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\2c83937e-adbd-5aea-aa4b-27e4a1ddef81"))
                    {
                        if (key != null)
                        {
                            var dispVer = key.GetValue("DisplayVersion") as string;
                            var instLoc = key.GetValue("InstallLocation") as string;
                            if (!string.IsNullOrEmpty(dispVer)) detectedVersion = dispVer.Trim();
                            if (!string.IsNullOrEmpty(instLoc) && Directory.Exists(instLoc)) detectedLocation = instLoc;
                        }
                    }
                }
                catch { }

                if (string.IsNullOrEmpty(detectedVersion))
                {
                    try
                    {
                        using (var key = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\2c83937e-adbd-5aea-aa4b-27e4a1ddef81"))
                        {
                            if (key != null)
                            {
                                var dispVer = key.GetValue("DisplayVersion") as string;
                                var instLoc = key.GetValue("InstallLocation") as string;
                                if (!string.IsNullOrEmpty(dispVer)) detectedVersion = dispVer.Trim();
                                if (!string.IsNullOrEmpty(instLoc) && Directory.Exists(instLoc)) detectedLocation = instLoc;
                            }
                        }
                    }
                    catch { }
                }

                if (!string.IsNullOrEmpty(detectedLocation))
                {
                    _targetInstallDir = detectedLocation;
                    if (_txtInstallDir != null) _txtInstallDir.Text = _targetInstallDir;
                }

                var localExe = Path.Combine(_targetInstallDir, "Neptune Music.exe");
                var uninstallerExe = Path.Combine(_targetInstallDir, "Uninstall Neptune Music.exe");

                if (File.Exists(localExe) || File.Exists(uninstallerExe) || !string.IsNullOrEmpty(detectedVersion))
                {
                    _isAlreadyInstalled = true;
                }

                // 2. Eger kayit defterinde surum bulunamadiysa Uninstall Neptune Music.exe dosyasini oku (bu dosya 26.0.0 ProductVersion tasir)
                if (string.IsNullOrEmpty(detectedVersion) && File.Exists(uninstallerExe))
                {
                    try
                    {
                        var vi = FileVersionInfo.GetVersionInfo(uninstallerExe);
                        var pv = vi.ProductVersion;
                        var fv = vi.FileVersion;
                        var v = (!string.IsNullOrEmpty(pv) ? pv : fv);
                        if (!string.IsNullOrEmpty(v) && !v.StartsWith("0.")) detectedVersion = v.Trim();
                    }
                    catch { }
                }

                // 3. Eger hala bulunamadiysa resources\app-update.yml icinden surumu oku
                if (string.IsNullOrEmpty(detectedVersion))
                {
                    try
                    {
                        var appUpdateYml = Path.Combine(_targetInstallDir, "resources", "app-update.yml");
                        if (File.Exists(appUpdateYml))
                        {
                            var lines = File.ReadAllLines(appUpdateYml);
                            foreach (var line in lines)
                            {
                                if (line.Trim().StartsWith("version:", StringComparison.OrdinalIgnoreCase))
                                {
                                    detectedVersion = line.Substring(line.IndexOf(':') + 1).Trim();
                                    break;
                                }
                            }
                        }
                    }
                    catch { }
                }

                // 4. Son care Neptune Music.exe (Electron ikilisi surumunu - 44.x - ASLA kabul etme!)
                if (string.IsNullOrEmpty(detectedVersion) && File.Exists(localExe))
                {
                    try
                    {
                        var vi = FileVersionInfo.GetVersionInfo(localExe);
                        var pv = vi.ProductVersion;
                        if (!string.IsNullOrEmpty(pv) && !pv.StartsWith("44.") && !string.Equals(vi.ProductName, "Electron", StringComparison.OrdinalIgnoreCase))
                        {
                            detectedVersion = pv.Trim();
                        }
                    }
                    catch { }
                }

                if (string.IsNullOrEmpty(detectedVersion))
                {
                    detectedVersion = _remoteVersion;
                }

                _localInstalledVersion = detectedVersion.Trim().TrimStart('v', 'V');
            }
            catch { }
        }

        private static int CompareVersions(string v1, string v2)
        {
            if (string.IsNullOrEmpty(v1) && string.IsNullOrEmpty(v2)) return 0;
            if (string.IsNullOrEmpty(v1)) return -1;
            if (string.IsNullOrEmpty(v2)) return 1;

            try
            {
                v1 = v1.Trim().TrimStart('v', 'V');
                v2 = v2.Trim().TrimStart('v', 'V');

                var p1 = v1.Split('.');
                var p2 = v2.Split('.');
                int maxLen = Math.Max(p1.Length, p2.Length);

                for (int i = 0; i < maxLen; i++)
                {
                    int n1 = 0;
                    if (i < p1.Length) int.TryParse(p1[i], out n1);
                    int n2 = 0;
                    if (i < p2.Length) int.TryParse(p2[i], out n2);

                    if (n1 > n2) return 1;
                    if (n1 < n2) return -1;
                }
                return 0;
            }
            catch
            {
                return 0;
            }
        }

        private static string ExtractJsonString(string json, string key)
        {
            if (string.IsNullOrEmpty(json) || string.IsNullOrEmpty(key)) return null;
            var pattern = "\"" + key + "\"\\s*:\\s*\"([^\"]+)\"";
            var match = Regex.Match(json, pattern);
            if (match.Success && match.Groups.Count > 1)
            {
                return match.Groups[1].Value;
            }
            return null;
        }

        private static long ExtractJsonLong(string json, string key, long defaultValue)
        {
            if (string.IsNullOrEmpty(json) || string.IsNullOrEmpty(key)) return defaultValue;
            var pattern = "\"" + key + "\"\\s*:\\s*([0-9]+)";
            var match = Regex.Match(json, pattern);
            if (match.Success && match.Groups.Count > 1)
            {
                long val;
                if (long.TryParse(match.Groups[1].Value, out val)) return val;
            }
            return defaultValue;
        }

        private void ParseManifestJson(string json)
        {
            if (string.IsNullOrEmpty(json)) return;

            var v = ExtractJsonString(json, "version");
            var fn = ExtractJsonString(json, "fileName");
            var p = ExtractJsonString(json, "path");
            var u = ExtractJsonString(json, "url");
            var sz = ExtractJsonLong(json, "size", 312L * 1024L * 1024L);
            var notes = ExtractJsonString(json, "notes");

            if (!string.IsNullOrEmpty(v)) _remoteVersion = v.Trim();

            // Exe adini latest.json icindeki fileName, path veya url alanlarindan cikar
            string exeName = null;
            if (!string.IsNullOrEmpty(fn)) exeName = fn.Trim();
            else if (!string.IsNullOrEmpty(p)) exeName = p.Trim();
            else if (!string.IsNullOrEmpty(u))
            {
                try
                {
                    var uri = new Uri(u.Trim());
                    exeName = Path.GetFileName(uri.LocalPath);
                }
                catch
                {
                    exeName = Path.GetFileName(u.Trim());
                }
            }

            if (!string.IsNullOrEmpty(exeName))
            {
                int qIdx = exeName.IndexOf('?');
                if (qIdx > 0) exeName = exeName.Substring(0, qIdx);
                _remoteExeName = exeName;
            }
            else
            {
                _remoteExeName = "NeptuneMusicV" + (!string.IsNullOrEmpty(v) ? v : "26.0") + ".exe";
            }

            // Exe indirme baglantisini cozumle
            if (!string.IsNullOrEmpty(u) && (u.StartsWith("http://", StringComparison.OrdinalIgnoreCase) || u.StartsWith("https://", StringComparison.OrdinalIgnoreCase)))
            {
                _remotePayloadUrl = u.Trim();
            }
            else
            {
                _remotePayloadUrl = "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/" + _remoteExeName;
            }

            if (sz > 0) _remotePayloadSize = sz;
            if (!string.IsNullOrEmpty(notes)) _remoteReleaseNotes = notes;

            _manifestLoaded = true;
        }

        private void CheckCloudflareUpdatesAsync()
        {
            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    System.Net.ServicePointManager.SecurityProtocol =
                        (System.Net.SecurityProtocolType)3072 | // Tls12
                        (System.Net.SecurityProtocolType)768 |  // Tls11
                        System.Net.SecurityProtocolType.Tls;

                    string[] manifestUrls = new string[]
                    {
                        "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/latest.json",
                        "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/updates/latest.json"
                    };

                    string json = null;
                    foreach (var mUrl in manifestUrls)
                    {
                        try
                        {
                            var req = (System.Net.HttpWebRequest)System.Net.WebRequest.Create(mUrl);
                            req.Timeout = 4000;
                            req.ReadWriteTimeout = 4000;
                            req.UserAgent = "NeptuneSetupUI-Web/" + _appVersion;

                            using (var resp = (System.Net.HttpWebResponse)req.GetResponse())
                            using (var s = resp.GetResponseStream())
                            using (var reader = new StreamReader(s, Encoding.UTF8))
                            {
                                json = reader.ReadToEnd();
                            }

                            if (!string.IsNullOrEmpty(json) && json.IndexOf("\"version\"", StringComparison.OrdinalIgnoreCase) >= 0)
                            {
                                break;
                            }
                        }
                        catch { }
                    }

                    if (!string.IsNullOrEmpty(json))
                    {
                        ParseManifestJson(json);
                        Dispatcher.Invoke(new Action(OnCloudflareCheckFinished));
                    }
                }
                catch (Exception ex)
                {
                    Dispatcher.Invoke(new Action(delegate
                    {
                        OnCloudflareCheckFailed(ex.Message);
                    }));
                }
            });
        }

        private void OnCloudflareCheckFinished()
        {
            if (!string.IsNullOrEmpty(_remoteVersion) && _txtVersion != null)
            {
                _txtVersion.Text = "v" + _remoteVersion;
            }

            if (_isAlreadyInstalled && !string.IsNullOrEmpty(_localInstalledVersion))
            {
                int cmp = CompareVersions(_remoteVersion, _localInstalledVersion);
                if (cmp > 0)
                {
                    // Yeni bir surum bulundu! Kullaniciya sormak uzere modali acalim
                    ShowUpdateModal();
                }
                else
                {
                    _isUpdateMode = false;
                    UpdateLocalizationStrings();
                }
            }
            else
            {
                _isUpdateMode = false;
                UpdateLocalizationStrings();
            }
        }

        private void OnCloudflareCheckFailed(string error)
        {
            if (_isAlreadyInstalled && !string.IsNullOrEmpty(_localInstalledVersion) && _txtVersion != null)
            {
                _txtVersion.Text = "v" + _localInstalledVersion;
            }
        }

        private void CloseRunningNeptuneInstances()
        {
            try
            {
                var procs = Process.GetProcessesByName("Neptune Music");
                for (int i = 0; i < procs.Length; i++)
                {
                    try { procs[i].CloseMainWindow(); } catch { }
                }
                Thread.Sleep(250);
                var procs2 = Process.GetProcessesByName("Neptune Music");
                for (int i = 0; i < procs2.Length; i++)
                {
                    try { procs2[i].Kill(); } catch { }
                }
            }
            catch { }
        }

        private void StartWebDownloadAndInstall()
        {
            _simulatedProgress = 2.0;
            _targetProgress = 4.0;

            _txtProgressStatus.Text = "Cloudflare R2 Güncelleme Manifesti Okunuyor...";
            _txtProgressSub.Text = "latest.json üzerinden indirilecek exe dosya adı çözümleniyor...";
            _txtProgressPercent.Text = "%0";

            _pollTimer = new DispatcherTimer
            {
                Interval = TimeSpan.FromMilliseconds(50)
            };
            _pollTimer.Tick += OnPollTickWeb;
            _pollTimer.Start();

            ThreadPool.QueueUserWorkItem(delegate
            {
                if (!_manifestLoaded)
                {
                    string[] manifestUrls = new string[]
                    {
                        "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/latest.json",
                        "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/updates/latest.json"
                    };

                    foreach (var mUrl in manifestUrls)
                    {
                        try
                        {
                            System.Net.ServicePointManager.SecurityProtocol =
                                (System.Net.SecurityProtocolType)3072 | // Tls12
                                (System.Net.SecurityProtocolType)768 |  // Tls11
                                System.Net.SecurityProtocolType.Tls;

                            var req = (System.Net.HttpWebRequest)System.Net.WebRequest.Create(mUrl);
                            req.Timeout = 4500;
                            req.ReadWriteTimeout = 4500;
                            req.UserAgent = "NeptuneSetupUI-Web/" + _appVersion;

                            using (var resp = (System.Net.HttpWebResponse)req.GetResponse())
                            using (var s = resp.GetResponseStream())
                            using (var reader = new StreamReader(s, Encoding.UTF8))
                            {
                                var json = reader.ReadToEnd();
                                if (!string.IsNullOrEmpty(json) && json.IndexOf("\"version\"", StringComparison.OrdinalIgnoreCase) >= 0)
                                {
                                    ParseManifestJson(json);
                                    break;
                                }
                            }
                        }
                        catch { }
                    }
                }

                Dispatcher.Invoke(new Action(delegate
                {
                    BeginDownloadPayloadExe();
                }));
            });
        }

        private static string GetInstallerCacheDir()
        {
            string primary = @"C:\NeptuneMusicInstaller";
            try
            {
                if (!Directory.Exists(primary))
                {
                    Directory.CreateDirectory(primary);
                }
                string testFile = Path.Combine(primary, ".test_perm");
                File.WriteAllText(testFile, "1");
                File.Delete(testFile);
                return primary;
            }
            catch
            {
                string fallback = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "NeptuneMusicInstaller");
                try
                {
                    if (!Directory.Exists(fallback)) Directory.CreateDirectory(fallback);
                }
                catch { }
                return fallback;
            }
        }

        private void BeginDownloadPayloadExe()
        {
            var cacheDir = GetInstallerCacheDir();
            _downloadedPayloadPath = Path.Combine(cacheDir, _remoteExeName);

            // 1. C:\NeptuneMusicInstaller altinda onceden indirilmis tam ve saglam exe var mi?
            if (File.Exists(_downloadedPayloadPath))
            {
                try
                {
                    var len = new FileInfo(_downloadedPayloadPath).Length;
                    if (len >= 100L * 1024L * 1024L)
                    {
                        _targetProgress = 76.0;
                        _txtProgressStatus.Text = _isUpdateMode ? "Neptune Music Güncelleniyor..." : "Neptune Music Kuruluyor...";
                        _txtProgressSub.Text = "C:\\NeptuneMusicInstaller önbelleğindeki paket kullanılıyor...";
                        ExecuteSilentInstallFromWebPayload();
                        return;
                    }
                    else
                    {
                        // Bozuk veya yarim kalmis kucuk dosyayi temizle
                        File.Delete(_downloadedPayloadPath);
                    }
                }
                catch { }
            }

            // 2. Masaustunde veya calisma dizininde mevcut mu? Varsa C:\NeptuneMusicInstaller'a kopyala ve kullan!
            var localDesktopExe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), _remoteExeName);
            if (!File.Exists(localDesktopExe))
            {
                localDesktopExe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "NeptuneMusicV26.2.exe");
            }
            if (!File.Exists(localDesktopExe))
            {
                localDesktopExe = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, _remoteExeName);
            }
            if (!File.Exists(localDesktopExe))
            {
                var userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
                var downloadsExe = Path.Combine(userProfile, "Downloads", _remoteExeName);
                if (!File.Exists(downloadsExe))
                {
                    downloadsExe = Path.Combine(userProfile, "Downloads", "NeptuneMusicV26.2.exe");
                }
                if (File.Exists(downloadsExe)) localDesktopExe = downloadsExe;
            }

            if (File.Exists(localDesktopExe) && new FileInfo(localDesktopExe).Length >= 100L * 1024L * 1024L)
            {
                try
                {
                    File.Copy(localDesktopExe, _downloadedPayloadPath, true);
                    _targetProgress = 76.0;
                    _txtProgressStatus.Text = _isUpdateMode ? "Neptune Music Güncelleniyor..." : "Neptune Music Kuruluyor...";
                    _txtProgressSub.Text = "Kurulum paketi önbelleğe kopyalandı ve sisteme yerleştiriliyor...";
                    ExecuteSilentInstallFromWebPayload();
                    return;
                }
                catch { }
            }

            _downloadUrls.Clear();
            _downloadAttemptIndex = 0;

            // 1. Cloudflare R2 kok dizinindeki exe (cunku yuklemeler kok dizine yapildi)
            var rootUrl = "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/" + _remoteExeName;
            _downloadUrls.Add(rootUrl);

            // 2. latest.json icinde belirtilen url (eger farkliysa)
            if (!string.IsNullOrEmpty(_remotePayloadUrl) && !_downloadUrls.Contains(_remotePayloadUrl))
            {
                _downloadUrls.Add(_remotePayloadUrl);
            }

            // 3. /updates/ alt klasor alternatifi
            var updatesUrl = "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/updates/" + _remoteExeName;
            if (!_downloadUrls.Contains(updatesUrl))
            {
                _downloadUrls.Add(updatesUrl);
            }

            TryDownloadCandidate();
        }

        private void TryDownloadCandidate()
        {
            if (_downloadAttemptIndex >= _downloadUrls.Count)
            {
                // Tum uzak adresler tukendi; masaustundeki veya yerel dizindeki paketi dene
                var localDesktopExe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), _remoteExeName);
                if (!File.Exists(localDesktopExe))
                {
                    localDesktopExe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "NeptuneMusicV26.2.exe");
                }
                if (!File.Exists(localDesktopExe))
                {
                    localDesktopExe = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, _remoteExeName);
                }
                if (!File.Exists(localDesktopExe))
                {
                    var userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
                    var downloadsExe = Path.Combine(userProfile, "Downloads", _remoteExeName);
                    if (!File.Exists(downloadsExe))
                    {
                        downloadsExe = Path.Combine(userProfile, "Downloads", "NeptuneMusicV26.2.exe");
                    }
                    if (File.Exists(downloadsExe)) localDesktopExe = downloadsExe;
                }

                if (File.Exists(localDesktopExe) && new FileInfo(localDesktopExe).Length > 50L * 1024L * 1024L)
                {
                    try
                    {
                        File.Copy(localDesktopExe, _downloadedPayloadPath, true);
                        _targetProgress = 76.0;
                        _txtProgressStatus.Text = _isUpdateMode ? "Neptune Music Güncelleniyor..." : "Neptune Music Kuruluyor...";
                        _txtProgressSub.Text = "Yerel kurulum paketi sisteme yerleştiriliyor...";
                        ExecuteSilentInstallFromWebPayload();
                        return;
                    }
                    catch { }
                }

                if (_pollTimer != null) _pollTimer.Stop();
                ShowErrorModal("Kurulum paketi (" + _remoteExeName + ") Cloudflare sunucusundan indirilemedi. Lütfen internet bağlantınızı kontrol edin veya masaüstündeki " + _remoteExeName + " dosyasını doğrudan çalıştırın.");
                return;
            }

            string currentUrl = _downloadUrls[_downloadAttemptIndex];
            _downloadAttemptIndex++;

            _txtProgressStatus.Text = _isUpdateMode
                ? string.Format("Güncelleme Paketi İndiriliyor: {0}", _remoteExeName)
                : string.Format("Kurulum Paketi İndiriliyor: {0}", _remoteExeName);
            _txtProgressSub.Text = string.Format("Cloudflare R2 üzerinden {0} indiriliyor...", _remoteExeName);

            _downloadStopwatch = Stopwatch.StartNew();
            _downloadPrevBytes = 0;
            _downloadCurrentSpeedMBps = 0.0;

            if (_downloadClient != null)
            {
                try { _downloadClient.Dispose(); } catch { }
            }

            _downloadClient = new System.Net.WebClient();
            System.Net.ServicePointManager.SecurityProtocol =
                (System.Net.SecurityProtocolType)3072 | // Tls12
                (System.Net.SecurityProtocolType)768 |  // Tls11
                System.Net.SecurityProtocolType.Tls;

            _downloadClient.DownloadProgressChanged += (s, e) =>
            {
                Dispatcher.Invoke(new Action(delegate
                {
                    long received = e.BytesReceived;
                    long total = e.TotalBytesToReceive > 0 ? e.TotalBytesToReceive : _remotePayloadSize;
                    if (total <= 0) total = 185L * 1024L * 1024L;

                    double pct = (double)received / total;
                    if (pct > 1.0) pct = 1.0;

                    // Indirme asamasi genel ilerlemenin %74'unu temsil eder
                    _targetProgress = Math.Max(_targetProgress, pct * 74.0);

                    double elapsedSec = _downloadStopwatch.Elapsed.TotalSeconds;
                    if (elapsedSec > 0.25)
                    {
                        double bytesDelta = received - _downloadPrevBytes;
                        _downloadCurrentSpeedMBps = (bytesDelta / elapsedSec) / (1024.0 * 1024.0);
                        _downloadPrevBytes = received;
                        _downloadStopwatch.Restart();
                    }

                    double curMB = (double)received / (1024.0 * 1024.0);
                    double totMB = (double)total / (1024.0 * 1024.0);

                    string speedStr = string.Format(CultureInfo.InvariantCulture, "{0:F1} MB/s", _downloadCurrentSpeedMBps > 0.05 ? _downloadCurrentSpeedMBps : 8.5);
                    _txtProgressSub.Text = string.Format(
                        CultureInfo.InvariantCulture,
                        "{0:F1} MB / {1:F1} MB ({2}) - {3}",
                        curMB,
                        totMB,
                        speedStr,
                        _remoteExeName
                    );
                }));
            };

            _downloadClient.DownloadFileCompleted += (s, e) =>
            {
                Dispatcher.Invoke(new Action(delegate
                {
                    if (e.Error != null)
                    {
                        // Bu adres basarisiz olduysa bir sonraki adresi dene!
                        TryDownloadCandidate();
                        return;
                    }

                    if (e.Cancelled)
                    {
                        if (_pollTimer != null) _pollTimer.Stop();
                        return;
                    }

                    // Eger dosya boyutu 1 MB'dan kucukse (ornegin 404 HTML sayfasi indi ise) diger adresi dene
                    if (File.Exists(_downloadedPayloadPath) && new FileInfo(_downloadedPayloadPath).Length < 1024 * 1024)
                    {
                        try { File.Delete(_downloadedPayloadPath); } catch { }
                        TryDownloadCandidate();
                        return;
                    }

                    // Basarili indirme! Sessiz kurulumu baslat
                    _targetProgress = 78.0;
                    _txtProgressStatus.Text = _isUpdateMode ? "Neptune Music Güncelleniyor..." : "Neptune Music Kuruluyor...";
                    _txtProgressSub.Text = string.Format("{0} bileşenleri sisteme yerleştiriliyor...", _remoteExeName);

                    ExecuteSilentInstallFromWebPayload();
                }));
            };

            try
            {
                var uri = new Uri(currentUrl);
                _downloadClient.DownloadFileAsync(uri, _downloadedPayloadPath);
            }
            catch
            {
                TryDownloadCandidate();
            }
        }

        private void ExecuteSilentInstallFromWebPayload()
        {
            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    CloseRunningNeptuneInstances();

                    var psi = new ProcessStartInfo
                    {
                        FileName = _downloadedPayloadPath,
                        Arguments = "/S /D=" + _targetInstallDir,
                        UseShellExecute = false,
                        CreateNoWindow = true
                    };

                    var proc = Process.Start(psi);
                    if (proc != null)
                    {
                        while (!proc.HasExited)
                        {
                            Thread.Sleep(200);
                            Dispatcher.Invoke(new Action(delegate
                            {
                                if (_targetProgress < 96.0)
                                {
                                    _targetProgress += 1.8;
                                }
                            }));
                        }
                    }

                    Dispatcher.Invoke(new Action(delegate
                    {
                        _targetProgress = 100.0;
                        _simulatedProgress = 100.0;
                        _txtProgressPercent.Text = "%100";
                        if (_pollTimer != null) _pollTimer.Stop();

                        // C:\NeptuneMusicInstaller altindaki kurulum dosyasi saklanir (sunucu tekrar mesgul edilmez)
                        OnInstallationComplete();
                    }));
                }
                catch (Exception ex)
                {
                    Dispatcher.Invoke(new Action(delegate
                    {
                        if (_pollTimer != null) _pollTimer.Stop();
                        ShowErrorModal("Kurulum çalıştırılamadı: " + ex.Message);
                    }));
                }
            });
        }

        private void OnPollTickWeb(object sender, EventArgs e)
        {
            if (_simulatedProgress < _targetProgress)
            {
                double delta = (_targetProgress - _simulatedProgress) * 0.28;
                if (delta < 0.3) delta = 0.3;
                _simulatedProgress = Math.Min(_targetProgress, _simulatedProgress + delta);
            }

            int pInt = (int)Math.Round(_simulatedProgress);
            _txtProgressPercent.Text = "%" + pInt;

            double trackWidth = _progressBarTrack.ActualWidth - 2;
            if (trackWidth > 10)
            {
                double fillWidth = (trackWidth * _simulatedProgress) / 100.0;
                _progressBarFill.Width = Math.Max(0, fillWidth);
                _progressGlowBead.Margin = new Thickness(Math.Max(0, fillWidth - 5), 0, 0, 0);
            }
        }

        private void ShowExitModal()
        {
            _exitModalOverlay.Visibility = Visibility.Visible;
            var anim = new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(180));
            _exitModalOverlay.BeginAnimation(OpacityProperty, anim);
        }

        private void HideExitModal()
        {
            var anim = new DoubleAnimation(1.0, 0.0, TimeSpan.FromMilliseconds(140));
            anim.Completed += (s, e) => _exitModalOverlay.Visibility = Visibility.Collapsed;
            _exitModalOverlay.BeginAnimation(OpacityProperty, anim);
        }

        private void ShowErrorModal(string message)
        {
            var txtDesc = _errorModalOverlay.FindName("txtErrorDesc") as TextBlock;
            if (txtDesc != null && !string.IsNullOrEmpty(message))
            {
                txtDesc.Text = message;
            }
            _errorModalOverlay.Visibility = Visibility.Visible;
            var anim = new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(180));
            _errorModalOverlay.BeginAnimation(OpacityProperty, anim);
        }

        private void HideErrorModal()
        {
            var anim = new DoubleAnimation(1.0, 0.0, TimeSpan.FromMilliseconds(140));
            anim.Completed += (s, e) => _errorModalOverlay.Visibility = Visibility.Collapsed;
            _errorModalOverlay.BeginAnimation(OpacityProperty, anim);
        }

        private void ConfirmAbort()
        {
            try
            {
                File.WriteAllText(_cmdFile, "[Setup]" + Environment.NewLine + "cmd=abort" + Environment.NewLine, new UTF8Encoding(false));
            }
            catch { }

            ExitCode = 1;
            Close();
        }

        private void UpdateInstallButtonState()
        {
            if (_isUninstallActive)
            {
                _btnInstall.IsEnabled = true;
                _btnInstall.Cursor = Cursors.Hand;
                _btnInstall.Foreground = Brushes.White;
                _btnInstall.Background = new LinearGradientBrush(
                    Color.FromRgb(225, 29, 72),
                    Color.FromRgb(159, 18, 57),
                    90.0
                );
                _btnInstall.BorderBrush = new SolidColorBrush(Color.FromArgb(140, 244, 63, 94));
                _btnInstall.Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(225, 29, 72),
                    BlurRadius = 14,
                    ShadowDepth = 0,
                    Opacity = 0.6
                };
                return;
            }

            var isChecked = _chkLicense.IsChecked == true;
            _btnInstall.IsEnabled = isChecked;

            if (isChecked)
            {
                _btnInstall.Cursor = Cursors.Hand;
                _btnInstall.Foreground = Brushes.White;
                _btnInstall.Background = new LinearGradientBrush(
                    Color.FromRgb(2, 132, 199),
                    Color.FromRgb(37, 99, 235),
                    90.0
                );
                _btnInstall.BorderBrush = new SolidColorBrush(Color.FromArgb(120, 56, 189, 248));
                _btnInstall.Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(2, 132, 199),
                    BlurRadius = 14,
                    ShadowDepth = 0,
                    Opacity = 0.7
                };
            }
            else
            {
                _btnInstall.Cursor = Cursors.No;
                _btnInstall.Foreground = new SolidColorBrush(Color.FromRgb(100, 116, 139));
                _btnInstall.Background = new SolidColorBrush(Color.FromArgb(90, 30, 41, 59));
                _btnInstall.BorderBrush = new SolidColorBrush(Color.FromArgb(80, 51, 65, 85));
                _btnInstall.Effect = null;
            }
        }

        private void SetLanguage(string lang)
        {
            _currentLang = lang;
            UpdateLocalizationStrings();
            UpdateDiskSpaceBadge();
        }

        private void UpdateLocalizationStrings()
        {
            // Dil pill butonlarinin aktiflik durumunu guncelle
            UpdatePillState(_btnLangTr, _currentLang == "tr");
            UpdatePillState(_btnLangEn, _currentLang == "en");
            UpdatePillState(_btnLangHu, _currentLang == "hu");
            UpdatePillState(_btnLangRu, _currentLang == "ru");

            if (_btnUninstall != null)
            {
                _btnUninstall.Visibility = (_isAlreadyInstalled && !_isUninstallActive) ? Visibility.Visible : Visibility.Collapsed;
                switch (_currentLang)
                {
                    case "en": _btnUninstall.Content = "Uninstall"; break;
                    case "hu": _btnUninstall.Content = "Eltávolítás"; break;
                    case "ru": _btnUninstall.Content = "Удалить"; break;
                    default: _btnUninstall.Content = "Uygulamayı Kaldır"; break;
                }
            }

            if (_isUninstallActive)
            {
                switch (_currentLang)
                {
                    case "en":
                        _txtTitle.Text = "Uninstalling Neptune Music";
                        _txtTagline.Text = "Component Removal Wizard";
                        _txtLicenseTerms.Text = "Are you sure you want to remove Neptune Music from your computer?\n\nThis will not delete your local library or downloaded audio files. You can reinstall Neptune Music anytime and pick up right where you left off.";
                        _chkDesktopShortcut.Content = "Keep user data and settings";
                        _btnInstall.Content = "Start Uninstall";
                        break;

                    case "hu":
                        _txtTitle.Text = "Neptune Music Eltávolítása";
                        _txtTagline.Text = "Alkalmazás Eltávolító Varázsló";
                        _txtLicenseTerms.Text = "Biztosan el szeretné távolítani a Neptune Music alkalmazást a számítógépéről?\n\nAz eltávolítás nem törli a helyi zenei könyvtárát és a letöltött hangfájlokat. Bármikor újratelepítheti a Neptune Music-ot.";
                        _chkDesktopShortcut.Content = "Felhasználói adatok és beállítások megőrzése";
                        _btnInstall.Content = "Eltávolítás Indítása";
                        break;

                    case "ru":
                        _txtTitle.Text = "Удаление Neptune Music";
                        _txtTagline.Text = "Мастер удаления приложения";
                        _txtLicenseTerms.Text = "Вы уверены, что хотите удалить Neptune Music с вашего компьютера?\n\nУдаление не затронет вашу локальную фонотеку и загруженные треки. Вы сможете восстановить приложение в любое время.";
                        _chkDesktopShortcut.Content = "Сохранить данные пользователя и настройки";
                        _btnInstall.Content = "Начать удаление";
                        break;

                    default: // tr
                        _txtTitle.Text = "Neptune Music Kaldırılıyor";
                        _txtTagline.Text = "Uygulama ve Bileşenleri Kaldırma Sihirbazı";
                        _txtLicenseTerms.Text = "Neptune Music uygulamasını bilgisayarınızdan kaldırmak istediğinize emin misiniz?\n\nKaldırma işlemi yerel kütüphanenizi ve indirilen ses dosyalarınızı silmez. İstediğiniz zaman Neptune Music'i yeniden kurabilir ve müziklerinize kaldığınız yerden devam edebilirsiniz.";
                        _chkDesktopShortcut.Content = "Kullanıcı verilerini ve ayarları koru";
                        _btnInstall.Content = "Kaldırmayı Başlat";
                        break;
                }
                return;
            }

            switch (_currentLang)
            {
                case "en":
                    _txtTitle.Text = "Neptune Music";
                    _txtTagline.Text = _isUpdateMode ? ("Neptune Music v" + _remoteVersion + " Update") : (_isAlreadyInstalled ? ("Neptune Music v" + _localInstalledVersion + " Installed") : "Next-Generation Desktop Media and Music Studio");
                    _chkLicense.Content = "I have read and accept the legal disclaimer and terms of use.";
                    _chkDesktopShortcut.Content = "Create desktop shortcut";
                    _chkAutoLaunch.Content = "Launch Neptune Music when setup finishes";
                    _btnCancel.Content = "Cancel";
                    _btnInstall.Content = _isUpdateMode ? "Update Now" : (_isAlreadyInstalled ? "Reinstall / Repair" : "Start Install");
                    _txtProgressStatus.Text = "Installing Neptune Music...";
                    _txtProgressSub.Text = "Extracting components and audio engine package...";
                    _txtLicenseTerms.Text =
                        "NEPTUNE MUSIC - LEGAL DISCLAIMER AND TERMS OF SERVICE\n\n" +
                        "1. SCOPE AND NATURE\n" +
                        "Neptune Music is an independent, open-source personal media player and local library software. It does not host, store, broadcast, or distribute any copyrighted audio or video media on its own infrastructure.\n\n" +
                        "2. THIRD-PARTY PLATFORMS AND USER RESPONSIBILITY\n" +
                        "Content resolution, streaming, and offline caching operations from third-party services (such as YouTube or Spotify) are executed solely on the user's local machine and personal network connection at the explicit request of the end user. Ensuring full compliance with intellectual property laws, licensing terms, and third-party terms of service rests exclusively with the end user.\n\n" +
                        "3. LIMITATION OF LIABILITY (AS-IS)\n" +
                        "This software is provided 'AS-IS' without warranty of any kind. Under no circumstances shall Neptune Music developers or contributors be held liable for any direct, indirect, incidental, or consequential damages resulting from personal use or breach of third-party terms.\n\n" +
                        "By continuing the installation, you unconditionally agree to the terms described above.";
                    break;

                case "hu":
                    _txtTitle.Text = "Neptune Music";
                    _txtTagline.Text = _isUpdateMode ? ("Neptune Music v" + _remoteVersion + " Frissítés") : (_isAlreadyInstalled ? ("Neptune Music v" + _localInstalledVersion + " Telepítve") : "Új Generációs Asztali Média és Zenei Stúdió");
                    _chkLicense.Content = "Elolvastam és elfogadom a jogi nyilatkozatot és a felhasználási feltételeket.";
                    _chkDesktopShortcut.Content = "Asztali parancsikon létrehozása";
                    _chkAutoLaunch.Content = "Neptune Music indítása a telepítés befejezésekor";
                    _btnCancel.Content = "Mégse";
                    _btnInstall.Content = _isUpdateMode ? "Frissítés Most" : (_isAlreadyInstalled ? "Újratelepítés / Javítás" : "Telepítés indítása");
                    _txtProgressStatus.Text = "Neptune Music telepítése folyamatban...";
                    _txtProgressSub.Text = "Összetevők és hangmotor kicsomagolása...";
                    _txtLicenseTerms.Text =
                        "NEPTUNE MUSIC - JOGI NYILATKOZAT ÉS HASZNÁLATI FELTÉTELEK\n\n" +
                        "1. HATÁSKÖR ÉS JELLEG\n" +
                        "A Neptune Music egy független, nyílt forráskódú személyes médialejátszó és helyi könyvtárkezelő szoftver. Saját szerverein vagy infrastruktúráján semmilyen szerzői joggal védett médiafájlt nem tárol, nem sugároz és nem terjeszt.\n\n" +
                        "2. HARMADIK FELEK ÉS FELHASZNÁLÓI FELELŐSSÉG\n" +
                        "A külső platformokról (például YouTube vagy Spotify) történő adatlekérés és gyorsítótárazás kizárólag a végfelhasználó kérésére, a felhasználó helyi eszközén és hálózati kapcsolatán keresztül valósul meg. A szellemi tulajdonjogok és szolgáltatási feltételek betartásáért kizárólag a felhasználó felel.\n\n" +
                        "3. FELELŐSSÉG KIZÁRÁSA (AS-IS)\n" +
                        "A szoftver jelenlegi állapotában ('AS-IS') érhető el. A fejlesztők nem vonhatók felelősségre semmilyen közvetlen vagy közvetett kárért.\n\n" +
                        "A telepítés folytatásával Ön feltétel nélkül elfogadja a fenti feltételeket.";
                    break;

                case "ru":
                    _txtTitle.Text = "Neptune Music";
                    _txtTagline.Text = _isUpdateMode ? ("Обновление Neptune Music v" + _remoteVersion) : (_isAlreadyInstalled ? ("Neptune Music v" + _localInstalledVersion + " установлена") : "Музыкальная студия нового поколения для рабочего стола");
                    _chkLicense.Content = "Я прочитал(а) и принимаю условия использования и правовую информацию.";
                    _chkDesktopShortcut.Content = "Создать ярлык на рабочем столе";
                    _chkAutoLaunch.Content = "Запустить Neptune Music после завершения";
                    _btnCancel.Content = "Отмена";
                    _btnInstall.Content = _isUpdateMode ? "Обновить сейчас" : (_isAlreadyInstalled ? "Переустановить / Восстановить" : "Начать установку");
                    _txtProgressStatus.Text = "Установка Neptune Music...";
                    _txtProgressSub.Text = "Распаковка компонентов и звукового движка...";
                    _txtLicenseTerms.Text =
                        "NEPTUNE MUSIC - ПРАВОВАЯ ИНФОРМАЦИЯ И УСЛОВИЯ ИСПОЛЬЗОВАНИЯ\n\n" +
                        "1. ОБЛАСТЬ ПРИМЕНЕНИЯ\n" +
                        "Neptune Music - независимый персональный медиаплеер с открытым исходным кодом. Приложение не хранит, не размещает и не распространяет защищенный авторским правом контент на собственных серверах.\n\n" +
                        "2. СТОРОННИЕ СЕРВИСЫ И ОТВЕТСТВЕННОСТЬ ПОЛЬЗОВАТЕЛЯ\n" +
                        "Потоковое воспроизведение и локальное кэширование материалов со сторонних платформ (YouTube, Spotify и др.) осуществляются исключительно по запросу конечного пользователя через его локальное устройство и личное интернет-соединение. Соблюдение законодательства об авторских правах лежит исключительно на пользователе.\n\n" +
                        "3. ОГРАНИЧЕНИЕ ОТВЕТСТВЕННОСТИ\n" +
                        "Программное обеспечение предоставляется по принципу 'КАК ЕСТЬ' (AS-IS). Разработчики не несут ответственности за любые последствия использования ПО.\n\n" +
                        "Продолжая установку, вы полностью принимаете вышеуказанные условия.";
                    break;

                default: // tr
                    _txtTitle.Text = "Neptune Music";
                    _txtTagline.Text = _isUpdateMode ? ("Neptune Music v" + _remoteVersion + " Güncellemesi") : (_isAlreadyInstalled ? ("Neptune Music v" + _localInstalledVersion + " Sisteminizde Kurulu") : "Yeni Nesil Masaüstü Medya ve Müzik Stüdyosu");
                    _chkLicense.Content = "Yasal bilgilendirme ve kullanım şartlarını okudum, kabul ediyorum.";
                    _chkDesktopShortcut.Content = "Masaüstü kısayolu oluştur";
                    _chkAutoLaunch.Content = "Kurulum tamamlandığında Neptune Music'i başlat";
                    _btnCancel.Content = "Vazgeç";
                    _btnInstall.Content = _isUpdateMode ? "Şimdi Güncelle" : (_isAlreadyInstalled ? "Yeniden Kur / Onar" : "Kurulumu Başlat");
                    _txtProgressStatus.Text = "Neptune Music Kuruluyor...";
                    _txtProgressSub.Text = "Bileşenler ve ses motoru paketi açılıyor...";
                    _txtLicenseTerms.Text =
                        "NEPTUNE MUSIC - YASAL BİLGİLENDİRME VE HUKUKİ SORUMLULUK REDDİ\n\n" +
                        "1. KAPSAM VE NİTELİK\n" +
                        "Neptune Music, bağımsız ve açık kaynaklı bir kişisel medya oynatıcı ve yerel kütüphane yönetim yazılımıdır. Uygulama kendi sunucularında veya altyapısında hiçbir telifli ses, video veya medya dosyası barındırmaz, depolamaz, dağıtmaz ya da yayınlamaz.\n\n" +
                        "2. ÜÇÜNCÜ TARAF PLATFORMLAR VE SON KULLANICI SORUMLULUĞU\n" +
                        "Üçüncü taraf platformlardan (YouTube, Spotify vb.) gerçekleştirilen içerik çözümleme, akış ve yerel önbellekleme/indirme işlemleri; tamamen son kullanıcının kendi talebi, kişisel arşivleme ve çevrimdışı dinleme ihtiyacı doğrultusunda, kullanıcının yerel cihazı ve kişisel ağ bağlantısı üzerinden yürütülmektedir. Erişilen veya indirilen materyallerin fikri mülkiyet haklarına, telif mevzuatına ve ilgili üçüncü taraf platformların hizmet şartlarına uyum sağlama yükümlülüğü münferiden son kullanıcıya aittir.\n\n" +
                        "3. SORUMLULUK SINIRLAMASI (AS-IS)\n" +
                        "Bu yazılım 'olduğu gibi' (AS-IS) sağlanmakta olup; yazılımın kullanımından, üçüncü taraf kaynaklara erişimden veya yasal düzenlemelere aykırı kişisel eylemlerden kaynaklanabilecek doğrudan, dolaylı, maddi veya manevi hiçbir hukuki ve cezai sorumluluk Neptune Music geliştiricilerine ve katkıda bulunanlara yüklenemez.\n\n" +
                        "Kurulumu tamamlayarak yukarıda belirtilen şartları ve sorumlulukları peşinen kabul etmiş sayılırsınız.";
                    break;
            }
        }

        private void UpdatePillState(Button btn, bool isActive)
        {
            if (btn == null) return;
            if (isActive)
            {
                btn.Background = new SolidColorBrush(Color.FromRgb(2, 132, 199));
                btn.Foreground = Brushes.White;
            }
            else
            {
                btn.Background = Brushes.Transparent;
                btn.Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184));
            }
        }

        private void UpdateDiskSpaceBadge()
        {
            try
            {
                var root = Path.GetPathRoot(_targetInstallDir);
                var drive = new DriveInfo(root);
                var freeGb = drive.AvailableFreeSpace / (1024.0 * 1024.0 * 1024.0);

                string reqText = "Gerekli Alan: ~620 MB";
                string availText = string.Format("Kullanılabilir Alan: {0:F1} GB", freeGb);

                if (_currentLang == "en")
                {
                    reqText = "Required: ~620 MB";
                    availText = string.Format("Available: {0:F1} GB", freeGb);
                }
                else if (_currentLang == "hu")
                {
                    reqText = "Szükséges: ~620 MB";
                    availText = string.Format("Elérhető: {0:F1} GB", freeGb);
                }
                else if (_currentLang == "ru")
                {
                    reqText = "Требуется: ~620 МБ";
                    availText = string.Format("Доступно: {0:F1} ГБ", freeGb);
                }

                _txtDiskSpace.Text = reqText + "  •  " + availText;

                if (drive.AvailableFreeSpace < 650L * 1024L * 1024L)
                {
                    _txtDiskSpace.Foreground = new SolidColorBrush(Color.FromRgb(244, 63, 94));
                }
                else if (drive.AvailableFreeSpace < 1500L * 1024L * 1024L)
                {
                    _txtDiskSpace.Foreground = new SolidColorBrush(Color.FromRgb(245, 158, 11));
                }
                else
                {
                    _txtDiskSpace.Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248));
                }
            }
            catch
            {
                _txtDiskSpace.Text = "Gerekli Alan: ~620 MB";
            }
        }

        private void SwitchToUninstallView()
        {
            _isUninstallActive = true;
            _chkLicense.Visibility = Visibility.Collapsed;
            _chkAutoLaunch.Visibility = Visibility.Collapsed;
            if (_btnUninstall != null) _btnUninstall.Visibility = Visibility.Collapsed;
            UpdateLocalizationStrings();
            UpdateInstallButtonState();
        }

        private void SwitchBackFromUninstallView()
        {
            _isUninstallActive = false;
            _chkLicense.Visibility = Visibility.Visible;
            _chkAutoLaunch.Visibility = Visibility.Visible;
            if (_btnUninstall != null) _btnUninstall.Visibility = _isAlreadyInstalled ? Visibility.Visible : Visibility.Collapsed;
            UpdateLocalizationStrings();
            UpdateInstallButtonState();
        }

        private void PrepareUninstallView()
        {
            SwitchToUninstallView();
        }

        private void StartInstallation()
        {
            if (_isUninstallActive || _isUninstallMode)
            {
                StartUninstallProcess();
                return;
            }

            // Disk alani kontrolu
            try
            {
                var root = Path.GetPathRoot(_targetInstallDir);
                var drive = new DriveInfo(root);
                if (drive.AvailableFreeSpace < 400L * 1024L * 1024L)
                {
                    ShowErrorModal("Hedef sürücüde yeterli boş alan bulunmuyor (en az 600 MB boş alan gereklidir).");
                    return;
                }
            }
            catch { }

            // Komut dosyasini yaz (NSIS bunu bekliyor)
            try
            {
                var sb = new StringBuilder();
                sb.AppendLine("[Setup]");
                sb.AppendLine("cmd=install");
                sb.AppendLine("instDir=" + _targetInstallDir);
                sb.AppendLine("desktopShortcut=" + (_chkDesktopShortcut.IsChecked == true ? "1" : "0"));
                sb.AppendLine("autoLaunch=" + (_chkAutoLaunch.IsChecked == true ? "1" : "0"));
                File.WriteAllText(_cmdFile, sb.ToString(), new UTF8Encoding(false));
            }
            catch (Exception ex)
            {
                ShowErrorModal("Kurulum komutu iletilemedi: " + ex.Message);
                return;
            }

            // Sahne 1'den Sahne 2'ye gecis animasyonu
            var fadeOut = new DoubleAnimation(1.0, 0.0, TimeSpan.FromMilliseconds(200));
            fadeOut.Completed += (s, e) =>
            {
                _welcomePanel.Visibility = Visibility.Collapsed;
                _progressPanel.Visibility = Visibility.Visible;
                var fadeIn = new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(220));
                _progressPanel.BeginAnimation(OpacityProperty, fadeIn);
            };
            _welcomePanel.BeginAnimation(OpacityProperty, fadeOut);

            // Animasyon ritmini hizlandir
            _animSpeed = 2.4;

            StartBackgroundVideoDownload();

            if (_isWebMode)
            {
                StartWebDownloadAndInstall();
            }
            else
            {
                StartProgressMonitor();
            }
        }

        private void StartUninstallProcess()
        {
            var fadeOut = new DoubleAnimation(1.0, 0.0, TimeSpan.FromMilliseconds(200));
            fadeOut.Completed += (s, e) =>
            {
                _welcomePanel.Visibility = Visibility.Collapsed;
                _progressPanel.Visibility = Visibility.Visible;
                var fadeIn = new DoubleAnimation(0.0, 1.0, TimeSpan.FromMilliseconds(220));
                _progressPanel.BeginAnimation(OpacityProperty, fadeIn);
            };
            _welcomePanel.BeginAnimation(OpacityProperty, fadeOut);

            _animSpeed = 2.4;
            _txtProgressStatus.Text = "Neptune Music Kaldırılıyor...";
            _txtProgressSub.Text = "Bileşenler ve sistem kayıtları temizleniyor...";
            _targetProgress = 35.0;

            if (!_isWebMode)
            {
                try
                {
                    var sb = new StringBuilder();
                    sb.AppendLine("[Setup]");
                    sb.AppendLine("cmd=uninstall");
                    sb.AppendLine("keepUserData=" + (_chkDesktopShortcut.IsChecked == true ? "1" : "0"));
                    File.WriteAllText(_cmdFile, sb.ToString(), new UTF8Encoding(false));
                }
                catch { }
                StartProgressMonitor();
            }
            else
            {
                ExecuteUninstallWorkflow();
            }
        }

        private void ExecuteUninstallWorkflow()
        {
            CloseRunningNeptuneInstances();

            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    Thread.Sleep(300);
                    Dispatcher.Invoke(new Action(delegate { _targetProgress = 50.0; }));

                    var uninstaller = Path.Combine(_targetInstallDir, "Uninstall Neptune Music.exe");
                    if (File.Exists(uninstaller))
                    {
                        var psi = new ProcessStartInfo
                        {
                            FileName = uninstaller,
                            Arguments = "/currentuser /S",
                            UseShellExecute = false,
                            CreateNoWindow = true
                        };
                        using (var proc = Process.Start(psi))
                        {
                            if (proc != null) proc.WaitForExit();
                        }
                    }

                    Dispatcher.Invoke(new Action(delegate { _targetProgress = 80.0; }));

                    // Masaustu ve baslat menusu kisayollarini kaldir
                    try
                    {
                        var deskLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Neptune Music.lnk");
                        if (File.Exists(deskLnk)) File.Delete(deskLnk);

                        var progLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Neptune Music.lnk");
                        if (File.Exists(progLnk)) File.Delete(progLnk);
                    }
                    catch { }

                    // Kullanici verilerini koru secenegi kapaliysa appData temizle
                    bool keepData = true;
                    Dispatcher.Invoke(new Action(delegate { keepData = _chkDesktopShortcut.IsChecked == true; }));
                    if (!keepData)
                    {
                        try
                        {
                            var appData = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "neptune-music");
                            if (Directory.Exists(appData)) Directory.Delete(appData, true);
                        }
                        catch { }
                    }

                    // Kayit defteri temizligi
                    try
                    {
                        Microsoft.Win32.Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\2c83937e-adbd-5aea-aa4b-27e4a1ddef81", false);
                    }
                    catch { }

                    Thread.Sleep(400);

                    Dispatcher.Invoke(new Action(delegate
                    {
                        _targetProgress = 100.0;
                        _simulatedProgress = 100.0;
                        _txtProgressPercent.Text = "%100";
                        _txtProgressStatus.Text = "Kaldırma Tamamlandı";
                        _txtProgressStatus.Foreground = new SolidColorBrush(Color.FromRgb(52, 211, 153));
                        _txtProgressSub.Text = "Neptune Music sisteminizden başarıyla kaldırıldı.";

                        if (_pollTimer != null) _pollTimer.Stop();

                        var timer = new DispatcherTimer
                        {
                            Interval = TimeSpan.FromMilliseconds(1800)
                        };
                        timer.Tick += (s, e) =>
                        {
                            timer.Stop();
                            Close();
                        };
                        timer.Start();
                    }));
                }
                catch (Exception ex)
                {
                    Dispatcher.Invoke(new Action(delegate
                    {
                        if (_pollTimer != null) _pollTimer.Stop();
                        ShowErrorModal("Kaldırma işlemi sırasında hata oluştu: " + ex.Message);
                    }));
                }
            });
        }

        private void StartBackgroundVideoDownload()
        {
            ThreadPool.QueueUserWorkItem(delegate(object state)
            {
                try
                {
                    var appData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
                    var bgDir = Path.Combine(appData, "neptune-music", "backgrounds");
                    if (!Directory.Exists(bgDir))
                    {
                        Directory.CreateDirectory(bgDir);
                    }

                    var destFile = Path.Combine(bgDir, "background2.mp4");
                    if (File.Exists(destFile) && new FileInfo(destFile).Length > 10L * 1024L * 1024L)
                    {
                        return; // Dosya zaten tam ve saglam
                    }

                    var tempFile = destFile + ".part";
                    using (var client = new System.Net.WebClient())
                    {
                        System.Net.ServicePointManager.SecurityProtocol =
                            (System.Net.SecurityProtocolType)3072 | // Tls12
                            (System.Net.SecurityProtocolType)768 |  // Tls11
                            System.Net.SecurityProtocolType.Tls;

                        client.DownloadFile(
                            "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/background2.mp4",
                            tempFile
                        );

                        if (File.Exists(tempFile) && new FileInfo(tempFile).Length > 100L * 1024L)
                        {
                            if (File.Exists(destFile)) File.Delete(destFile);
                            File.Move(tempFile, destFile);
                        }
                    }
                }
                catch { }
            });
        }

        private void StartProgressMonitor()
        {
            _simulatedProgress = 2.0;
            _targetProgress = 6.0;

            _pollTimer = new DispatcherTimer
            {
                Interval = TimeSpan.FromMilliseconds(75)
            };
            _pollTimer.Tick += OnPollTick;
            _pollTimer.Start();
        }

        private void OnPollTick(object sender, EventArgs e)
        {
            // 1. Stage dosyasini oku
            string stage = null;
            if (File.Exists(_stageFile))
            {
                try
                {
                    var lines = File.ReadAllLines(_stageFile, Encoding.UTF8);
                    foreach (var l in lines)
                    {
                        var trimmed = l.Trim();
                        if (trimmed.StartsWith("stage=", StringComparison.OrdinalIgnoreCase))
                        {
                            stage = trimmed.Substring("stage=".Length).Trim().ToLowerInvariant();
                        }
                    }
                }
                catch { }
            }

            // 2. Hedef klasordeki gercek boyutu hesapla
            long currentDirBytes = 0;
            try
            {
                if (Directory.Exists(_targetInstallDir))
                {
                    var di = new DirectoryInfo(_targetInstallDir);
                    var files = di.GetFiles("*", SearchOption.AllDirectories);
                    for (int i = 0; i < files.Length; i++)
                    {
                        currentDirBytes += files[i].Length;
                    }
                }
            }
            catch { }

            // Ilerleme hesaplama (Arka plan videolari olmadan uygulama boyutu yaklasik 480 - 540 MB)
            if (currentDirBytes > 0)
            {
                double effectiveExpected = Math.Min(_estimatedSizeBytes, 520L * 1024L * 1024L);
                double diskRatio = (double)currentDirBytes / effectiveExpected;
                if (diskRatio > 0.95) diskRatio = 0.95;
                _targetProgress = Math.Max(_targetProgress, Math.Max(25.0, diskRatio * 95.0));
            }
            else if (stage == "extract" || stage == "clean")
            {
                // Arsiv acilirken ilerlemenin donmamasi icin yumusak taban
                if (_targetProgress < 38.0) _targetProgress += 0.25;
            }

            var doneFlag = Path.Combine(_targetInstallDir, "setup-done.flag");
            var mainExe = Path.Combine(_targetInstallDir, "Neptune Music.exe");

            if (stage == "done" || File.Exists(doneFlag) || (File.Exists(mainExe) && _simulatedProgress >= 65.0))
            {
                stage = "done";
                _targetProgress = 100.0;
                try
                {
                    if (File.Exists(doneFlag)) File.Delete(doneFlag);
                }
                catch { }
            }
            else if (stage == "extract" || currentDirBytes > 1024)
            {
                _txtProgressSub.Text = "Bileşenler ve varsayılan video (background2.mp4) hazırlanıyor...";
                _targetProgress = Math.Max(_targetProgress, 25.0);
            }
            else if (stage == "clean")
            {
                _txtProgressSub.Text = "Önceki sürüm kayıtları temizleniyor...";
                _targetProgress = Math.Max(_targetProgress, 14.0);
            }
            else if (stage == "shortcuts")
            {
                _txtProgressSub.Text = "Masaüstü kısayolları ve sistem kayıtları tanımlanıyor...";
                _targetProgress = Math.Max(_targetProgress, 94.0);
            }
            else if (stage == "error")
            {
                _pollTimer.Stop();
                ShowErrorModal("Kurulum esnasında arşiv çıkarma veya sistem yetkisi hatası oluştu.");
                return;
            }

            // Akici ilerleme interpolasyonu
            if (_simulatedProgress < _targetProgress)
            {
                double delta = (_targetProgress - _simulatedProgress) * 0.22;
                if (delta < 0.4) delta = 0.4;
                _simulatedProgress = Math.Min(_targetProgress, _simulatedProgress + delta);
            }

            int pInt = (int)Math.Round(_simulatedProgress);
            _txtProgressPercent.Text = "%" + pInt;

            // Bar genisligini guncelle
            double trackWidth = _progressBarTrack.ActualWidth - 2;
            if (trackWidth > 10)
            {
                double fillWidth = (trackWidth * _simulatedProgress) / 100.0;
                _progressBarFill.Width = Math.Max(0, fillWidth);
                _progressGlowBead.Margin = new Thickness(Math.Max(0, fillWidth - 5), 0, 0, 0);
            }

            // Tamamlanma Anı
            if (_simulatedProgress >= 98.5 && stage == "done")
            {
                _simulatedProgress = 100.0;
                _txtProgressPercent.Text = "%100";
                if (trackWidth > 10)
                {
                    _progressBarFill.Width = Math.Max(0, trackWidth);
                    _progressGlowBead.Margin = new Thickness(Math.Max(0, trackWidth - 5), 0, 0, 0);
                }
                _pollTimer.Stop();
                OnInstallationComplete();
            }
        }

        private void OnInstallationComplete()
        {
            _txtProgressPercent.Text = "%100";
            _txtProgressStatus.Text = "Kurulum Başarıyla Tamamlandı!";
            _txtProgressStatus.Foreground = new SolidColorBrush(Color.FromRgb(52, 211, 153));
            _txtProgressSub.Text = "Neptune Music başlatılıyor...";

            // Yesil-Mavi neon zafer pariltisi
            _progressBarFill.Background = new LinearGradientBrush(
                Color.FromRgb(16, 185, 129),
                Color.FromRgb(56, 189, 248),
                0.0
            );

            // Masaustu ve Baslat Menusu kisayollarini ve klasorunu olustur
            CreateDesktopAndStartMenuShortcuts();

            // Uygulamayi baslat
            if (_chkAutoLaunch.IsChecked == true)
            {
                try
                {
                    var exePath = Path.Combine(_targetInstallDir, "Neptune Music.exe");
                    if (File.Exists(exePath))
                    {
                        Process.Start(new ProcessStartInfo
                        {
                            FileName = exePath,
                            WorkingDirectory = _targetInstallDir
                        });
                    }
                }
                catch { }
            }

            // 900 ms sonra pencereyi zarifce sonumleyerek kapat ve arkada kalan yukleyici surecini sonlandir
            var closeTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(950) };
            closeTimer.Tick += (s, e) =>
            {
                closeTimer.Stop();
                ExitCode = 0;

                try
                {
                    var currentPid = Process.GetCurrentProcess().Id;
                    foreach (var proc in Process.GetProcesses())
                    {
                        try
                        {
                            if (proc.Id != currentPid && (proc.ProcessName.StartsWith("NeptuneMusicV", StringComparison.OrdinalIgnoreCase) || proc.ProcessName.StartsWith("NeptuneMusicPayload", StringComparison.OrdinalIgnoreCase) || proc.ProcessName.StartsWith("NeptuneMusicSetup", StringComparison.OrdinalIgnoreCase) || proc.ProcessName.StartsWith("NeptuneSetupUI", StringComparison.OrdinalIgnoreCase)))
                            {
                                proc.Kill();
                            }
                        }
                        catch { }
                    }
                }
                catch { }

                Close();
            };
            closeTimer.Start();
        }

        private void CreateDesktopAndStartMenuShortcuts()
        {
            try
            {
                if (_chkDesktopShortcut != null && _chkDesktopShortcut.IsChecked == false)
                {
                    return;
                }

                var exePath = Path.Combine(_targetInstallDir, "Neptune Music.exe");
                if (!File.Exists(exePath)) return;

                Type shellType = Type.GetTypeFromProgID("WScript.Shell");
                if (shellType == null) return;

                dynamic shell = Activator.CreateInstance(shellType);
                if (shell == null) return;

                var desktopPaths = new List<string>();
                try
                {
                    var d1 = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                    if (!string.IsNullOrEmpty(d1) && !desktopPaths.Contains(d1)) desktopPaths.Add(d1);
                }
                catch { }

                try
                {
                    var d2 = Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory);
                    if (!string.IsNullOrEmpty(d2) && !desktopPaths.Contains(d2)) desktopPaths.Add(d2);
                }
                catch { }

                try
                {
                    var userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
                    if (!string.IsNullOrEmpty(userProfile))
                    {
                        var profileDesktop = Path.Combine(userProfile, "Desktop");
                        if (Directory.Exists(profileDesktop) && !desktopPaths.Contains(profileDesktop))
                            desktopPaths.Add(profileDesktop);

                        var oneDriveDesktop = Path.Combine(userProfile, "OneDrive", "Desktop");
                        if (Directory.Exists(oneDriveDesktop) && !desktopPaths.Contains(oneDriveDesktop))
                            desktopPaths.Add(oneDriveDesktop);
                    }
                }
                catch { }

                foreach (var desk in desktopPaths)
                {
                    if (Directory.Exists(desk))
                    {
                        try
                        {
                            var shortcut = shell.CreateShortcut(Path.Combine(desk, "Neptune Music.lnk"));
                            shortcut.TargetPath = exePath;
                            shortcut.WorkingDirectory = _targetInstallDir;
                            shortcut.Description = "Neptune Music - Kozmik Masaüstü Müzik Stüdyosu";
                            shortcut.IconLocation = exePath + ",0";
                            shortcut.Save();
                        }
                        catch { }
                    }
                }

                // Baslat Menusu Klasoru ve Kisayolu
                try
                {
                    var programsPath = Environment.GetFolderPath(Environment.SpecialFolder.Programs);
                    if (Directory.Exists(programsPath))
                    {
                        var neptuneFolder = Path.Combine(programsPath, "Neptune Music");
                        if (!Directory.Exists(neptuneFolder)) Directory.CreateDirectory(neptuneFolder);

                        var shortcut = shell.CreateShortcut(Path.Combine(neptuneFolder, "Neptune Music.lnk"));
                        shortcut.TargetPath = exePath;
                        shortcut.WorkingDirectory = _targetInstallDir;
                        shortcut.Description = "Neptune Music - Kozmik Masaüstü Müzik Stüdyosu";
                        shortcut.IconLocation = exePath + ",0";
                        shortcut.Save();
                    }
                }
                catch { }
            }
            catch { }
        }

        // ==========================================
        // 60 FPS DIRECTX/WPF CANLI ANİMASYON TUVALİ
        // ==========================================

        private void InitStarfield()
        {
            _stars.Clear();
            for (int i = 0; i < 42; i++)
            {
                _stars.Add(new StarParticle
                {
                    X = _rand.NextDouble() * 740.0,
                    Y = _rand.NextDouble() * 540.0,
                    Radius = 0.8 + _rand.NextDouble() * 1.6,
                    SpeedY = 0.15 + _rand.NextDouble() * 0.45,
                    Alpha = 0.2 + _rand.NextDouble() * 0.7,
                    AlphaSpeed = 0.015 + _rand.NextDouble() * 0.03
                });
            }
        }

        private void OnCompositionRendering(object sender, EventArgs e)
        {
            _animTime += 0.016 * _animSpeed;

            _animCanvas.Children.Clear();

            // 1. Yildiz Tozu Parcaciklari
            foreach (var star in _stars)
            {
                star.Y -= star.SpeedY * _animSpeed;
                if (star.Y < 0)
                {
                    star.Y = 540;
                    star.X = _rand.NextDouble() * 740.0;
                }

                star.Alpha += star.AlphaSpeed;
                if (star.Alpha > 0.85 || star.Alpha < 0.15)
                {
                    star.AlphaSpeed = -star.AlphaSpeed;
                }

                var dot = new Ellipse
                {
                    Width = star.Radius * 2,
                    Height = star.Radius * 2,
                    Fill = new SolidColorBrush(Color.FromArgb((byte)(star.Alpha * 255), 224, 242, 254))
                };
                Canvas.SetLeft(dot, star.X);
                Canvas.SetTop(dot, star.Y);
                _animCanvas.Children.Add(dot);
            }

            // 2. Baslik Solu: Neptune Gezegeni ve Donen Yorunge Halkalari
            double planetCenterX = 44.0;
            double planetCenterY = 32.0;
            double planetRadius = 16.0;

            // Atmosfer Pariltisi
            var planetGlow = new Ellipse
            {
                Width = (planetRadius + 6) * 2,
                Height = (planetRadius + 6) * 2,
                Fill = new RadialGradientBrush(
                    Color.FromArgb(90, 56, 189, 248),
                    Color.FromArgb(0, 56, 189, 248)
                )
            };
            Canvas.SetLeft(planetGlow, planetCenterX - planetRadius - 6);
            Canvas.SetTop(planetGlow, planetCenterY - planetRadius - 6);
            _animCanvas.Children.Add(planetGlow);

            // Gezegen Govdesi
            var planet = new Ellipse
            {
                Width = planetRadius * 2,
                Height = planetRadius * 2,
                Fill = new RadialGradientBrush(
                    Color.FromRgb(56, 189, 248),
                    Color.FromRgb(15, 23, 42)
                )
                {
                    GradientOrigin = new Point(0.3, 0.3),
                    Center = new Point(0.5, 0.5)
                }
            };
            Canvas.SetLeft(planet, planetCenterX - planetRadius);
            Canvas.SetTop(planet, planetCenterY - planetRadius);
            _animCanvas.Children.Add(planet);

            // Yorunge Halkasi 1 (Eğimli Eliptik Cizgi)
            var ring1 = new Ellipse
            {
                Width = 48,
                Height = 16,
                Stroke = new SolidColorBrush(Color.FromArgb(140, 56, 189, 248)),
                StrokeThickness = 1.3,
                RenderTransformOrigin = new Point(0.5, 0.5),
                RenderTransform = new RotateTransform(25.0 + Math.Sin(_animTime * 0.8) * 4.0)
            };
            Canvas.SetLeft(ring1, planetCenterX - 24);
            Canvas.SetTop(ring1, planetCenterY - 8);
            _animCanvas.Children.Add(ring1);

            // Yorunge Halkasi 2 (Capraz Eliptik Cizgi)
            var ring2 = new Ellipse
            {
                Width = 52,
                Height = 14,
                Stroke = new SolidColorBrush(Color.FromArgb(100, 129, 140, 248)),
                StrokeThickness = 1.0,
                RenderTransformOrigin = new Point(0.5, 0.5),
                RenderTransform = new RotateTransform(-35.0 - Math.Cos(_animTime * 0.6) * 5.0)
            };
            Canvas.SetLeft(ring2, planetCenterX - 26);
            Canvas.SetTop(ring2, planetCenterY - 7);
            _animCanvas.Children.Add(ring2);

            // Yorunge Uzerinde Donen Uydu Boncugu
            double satAngle = _animTime * 2.2;
            double satX = planetCenterX + Math.Cos(satAngle) * 23.0;
            double satY = planetCenterY + Math.Sin(satAngle) * 7.5;
            var satellite = new Ellipse
            {
                Width = 4,
                Height = 4,
                Fill = new SolidColorBrush(Color.FromRgb(103, 232, 249)),
                Effect = new DropShadowEffect
                {
                    Color = Color.FromRgb(56, 189, 248),
                    BlurRadius = 8,
                    ShadowDepth = 0,
                    Opacity = 1.0
                }
            };
            Canvas.SetLeft(satellite, satX - 2);
            Canvas.SetTop(satellite, satY - 2);
            _animCanvas.Children.Add(satellite);

            // 3. Baslik Sagi: Canli Ekolayzer Spektrum Cubuklari
            double eqStartX = 470.0;
            double eqBaseY = 46.0;
            int barCount = 14;
            double barWidth = 3.2;
            double barGap = 3.0;

            for (int i = 0; i < barCount; i++)
            {
                double wave = Math.Sin(_animTime * 3.2 + i * 0.45) * Math.Cos(_animTime * 2.0 + i * 0.3);
                double barH = 5.0 + Math.Abs(wave) * 20.0;

                var bar = new Border
                {
                    Width = barWidth,
                    Height = barH,
                    CornerRadius = new CornerRadius(1.6),
                    Background = new LinearGradientBrush(
                        Color.FromArgb(180, 56, 189, 248),
                        Color.FromArgb(220, 99, 102, 241),
                        90.0
                    )
                };
                Canvas.SetLeft(bar, eqStartX + i * (barWidth + barGap));
                Canvas.SetTop(bar, eqBaseY - barH);
                _animCanvas.Children.Add(bar);
            }
        }

        private class StarParticle
        {
            public double X;
            public double Y;
            public double Radius;
            public double SpeedY;
            public double Alpha;
            public double AlphaSpeed;
        }
    }
}
