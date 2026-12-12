import 'package:flutter/material.dart';
import 'core/app_constants.dart';
import 'core/app_theme.dart';
import 'views/home_screen.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const RobotEvaluatorApp());
}

class RobotEvaluatorApp extends StatelessWidget {
  const RobotEvaluatorApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: AppConstants.appTitle,
      debugShowCheckedModeBanner: false,
      theme: AppTheme.darkTheme,
      home: const HomeScreen(),
    );
  }
}
