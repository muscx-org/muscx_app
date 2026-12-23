package com.muscx.player.ui

import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.muscx.player.R

/** Exact dark palette tokens extracted from the Stitch theme in `muscx_android`. */
object MuscxColors {
    val Background = Color(0xFF000000)
    val Surface = Color(0xFF000000)
    val SurfaceLow = Color(0xFF1A110F)
    val SurfaceContainer = Color(0xFF161616)
    val SurfaceContainerHigh = Color(0xFF222222)
    val SurfaceContainerHighest = Color(0xFF2C2C2C)
    val SurfaceBright = Color(0xFF333333)
    val OnSurface = Color(0xFFF1DEDB)
    val OnSurfaceVariant = Color(0xFFDCC0BB)
    val Outline = Color(0xFFA48B86)
    val OutlineVariant = Color(0xFF3D3D3D)

    val Primary = Color(0xFFFFB4A5)
    val OnPrimary = Color(0xFF601407)
    val PrimaryContainer = Color(0xFFFFFFFF)
    val OnPrimaryContainer = Color(0xFF0A0A0A)
    val Tertiary = Color(0xFF55DCBC)
    val Error = Color(0xFFFFB4AB)
}

object MuscxRadius {
    val Art = 8.dp
    val Md = 12.dp
    val Lg = 16.dp
    val Sheet = 24.dp
    val Pill = 999.dp
}

@OptIn(ExperimentalTextApi::class)
val NunitoFamily =
    FontFamily(
        Font(
            resId = R.font.nunito,
            weight = FontWeight.Normal,
            variationSettings = FontVariation.Settings(FontVariation.weight(400)),
        ),
        Font(
            resId = R.font.nunito,
            weight = FontWeight.Medium,
            variationSettings = FontVariation.Settings(FontVariation.weight(500)),
        ),
        Font(
            resId = R.font.nunito,
            weight = FontWeight.SemiBold,
            variationSettings = FontVariation.Settings(FontVariation.weight(600)),
        ),
        Font(
            resId = R.font.nunito,
            weight = FontWeight.Bold,
            variationSettings = FontVariation.Settings(FontVariation.weight(700)),
        ),
        Font(
            resId = R.font.nunito,
            weight = FontWeight.ExtraBold,
            variationSettings = FontVariation.Settings(FontVariation.weight(800)),
        ),
    )

val LatoFamily =
    FontFamily(
        Font(R.font.lato_regular, FontWeight.Normal),
        Font(R.font.lato_bold, FontWeight.Bold),
    )

val MuscxColorScheme =
    darkColorScheme(
        primary = MuscxColors.PrimaryContainer,
        onPrimary = MuscxColors.OnPrimaryContainer,
        primaryContainer = MuscxColors.PrimaryContainer,
        onPrimaryContainer = MuscxColors.OnPrimaryContainer,
        secondary = MuscxColors.Primary,
        onSecondary = MuscxColors.OnPrimary,
        tertiary = MuscxColors.Tertiary,
        background = MuscxColors.Background,
        onBackground = MuscxColors.OnSurface,
        surface = MuscxColors.Surface,
        onSurface = MuscxColors.OnSurface,
        surfaceVariant = MuscxColors.SurfaceContainerHigh,
        onSurfaceVariant = MuscxColors.OnSurfaceVariant,
        outline = MuscxColors.Outline,
        outlineVariant = MuscxColors.OutlineVariant,
        error = MuscxColors.Error,
    )

val MuscxTypography =
    Typography(
        bodyLarge =
            TextStyle(
                fontFamily = LatoFamily,
                fontSize = 16.sp,
                lineHeight = 24.sp,
                color = MuscxColors.OnSurface,
            ),
        bodySmall =
            TextStyle(
                fontFamily = LatoFamily,
                fontSize = 12.sp,
                lineHeight = 16.sp,
                color = MuscxColors.OnSurfaceVariant,
            ),
        titleLarge =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 18.sp,
                lineHeight = 24.sp,
                color = MuscxColors.OnSurface,
            ),
        displaySmall =
            TextStyle(
                fontFamily = NunitoFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 28.sp,
                lineHeight = 34.sp,
                letterSpacing = (-0.25).sp,
                color = MuscxColors.OnSurface,
            ),
        headlineMedium =
            TextStyle(
                fontFamily = NunitoFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 24.sp,
                lineHeight = 30.sp,
                letterSpacing = (-0.2).sp,
                color = MuscxColors.OnSurface,
            ),
        headlineSmall =
            TextStyle(
                fontFamily = NunitoFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 20.sp,
                lineHeight = 26.sp,
                color = MuscxColors.OnSurface,
            ),
        titleMedium =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 18.sp,
                lineHeight = 24.sp,
                color = MuscxColors.OnSurface,
            ),
        titleSmall =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.SemiBold,
                fontSize = 16.sp,
                lineHeight = 22.sp,
                color = MuscxColors.OnSurface,
            ),
        bodyMedium =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.Normal,
                fontSize = 14.sp,
                lineHeight = 20.sp,
                color = MuscxColors.OnSurface,
            ),
        labelLarge =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 14.sp,
                lineHeight = 20.sp,
                color = MuscxColors.OnSurface,
            ),
        labelMedium =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.Medium,
                fontSize = 12.sp,
                lineHeight = 16.sp,
                color = MuscxColors.OnSurfaceVariant,
            ),
        labelSmall =
            TextStyle(
                fontFamily = LatoFamily,
                fontWeight = FontWeight.Normal,
                fontSize = 11.sp,
                lineHeight = 14.sp,
                color = MuscxColors.OnSurfaceVariant,
            ),
    )
